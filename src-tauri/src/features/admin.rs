//! 管理员：用当前社区 accessToken 调用 ApiHub 管理接口。
//!
//! 请求走和社区中心相同的三级选路：校内直连（entrypoints 里的
//! `pi.xjtu-launcher.cn` + 解析覆盖）→ WebVPN → 云端。连接失败会继续尝试下一级；
//! 超时只对 GET 继续尝试，写操作不自动重试。令牌只从 vault 的
//! `sites["community"]` 读取，既不返回页面也不写日志。没有社区登录态时直接提示
//! 先去社区中心登录；401 / 403 分别映射为「登录已失效」和「当前账号不是管理员」，
//! 页面据此显示整页提示而不是反复报错。
use reqwest::{Method, StatusCode};
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, State, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(20);
const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 100;
const MAX_QUERY_CHARS: usize = 128;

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

/// ApiHub 的业务响应有时包在 `{"code":200,"data":...}` 里，有时直接返回
/// `{"items":[...]}`。只在 `data` 确实存在且非空时解包，避免把真正的
/// `data` 字段误当成外层信封。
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

fn validate_student_no(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if !(4..=32).contains(&value.len()) || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err("学号格式无效".into());
    }
    Ok(value.to_string())
}

fn token_prefix(raw: &str) -> Result<String, String> {
    let value = raw.trim();
    if value.is_empty()
        || value.len() > 128
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    {
        return Err("令牌编号无效".into());
    }
    Ok(value.to_string())
}

fn search_term(raw: Option<String>) -> Result<Option<String>, String> {
    let Some(raw) = raw else {
        return Ok(None);
    };
    let value = raw.trim();
    if value.chars().count() > MAX_QUERY_CHARS {
        return Err("搜索词过长".into());
    }
    Ok((!value.is_empty()).then(|| value.to_string()))
}

/// Surface the reason ApiHub puts in its error envelope instead of the bare
/// status code. 401/403 keep their dedicated messages in `request`.
fn status_error(status: StatusCode, value: &Value) -> String {
    crate::network::server_reason(value)
        .unwrap_or_else(|| format!("社区服务请求失败（HTTP {}）", status.as_u16()))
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
    match status {
        StatusCode::UNAUTHORIZED => Err("登录已失效，请重新登录社区".into()),
        StatusCode::FORBIDDEN => Err("当前账号不是管理员".into()),
        status if status.is_success() => Ok(payload(value)),
        status => Err(status_error(status, &value)),
    }
}

/// Current administrator identity. A valid non-admin token (200 with
/// `isAdmin: false`) is treated the same as the 403 the server may send.
#[tauri::command]
pub(crate) async fn admin_me(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let identity = request(&app, &state, Method::GET, "/admin/api/me", &[], None, true).await?;
    if identity.get("isAdmin").and_then(Value::as_bool) == Some(false) {
        return Err("当前账号不是管理员".into());
    }
    Ok(identity)
}

#[tauri::command]
pub(crate) async fn admin_users(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    q: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let q = search_term(q)?;
    let limit = limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT);
    let offset = offset.unwrap_or(0);
    let mut query = Vec::with_capacity(3);
    if let Some(q) = q {
        query.push(("q", q));
    }
    query.push(("limit", limit.to_string()));
    query.push(("offset", offset.to_string()));
    request(
        &app,
        &state,
        Method::GET,
        "/admin/api/users",
        &query,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn admin_set_user_disabled(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
    disabled: bool,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let id = validate_student_no(&stu_id)?;
    request(
        &app,
        &state,
        Method::POST,
        &format!("/admin/api/users/{id}/disabled"),
        &[],
        Some(json!({ "disabled": disabled })),
        false,
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn admin_delete_user(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let id = validate_student_no(&stu_id)?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/admin/api/users/{id}"),
        &[],
        None,
        false,
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn admin_tokens(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let id = validate_student_no(&stu_id)?;
    let query = [("stu_id", id)];
    request(
        &app,
        &state,
        Method::GET,
        "/admin/api/tokens",
        &query,
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn admin_revoke_token(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    prefix: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let prefix = token_prefix(&prefix)?;
    request(
        &app,
        &state,
        Method::POST,
        &format!("/admin/api/tokens/{prefix}/revoke"),
        &[],
        None,
        false,
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn admin_status(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    request(
        &app,
        &state,
        Method::GET,
        "/admin/api/status",
        &[],
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn admin_content(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    request(
        &app,
        &state,
        Method::GET,
        "/admin/api/content",
        &[],
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn admin_admins(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    request(
        &app,
        &state,
        Method::GET,
        "/admin/api/admins",
        &[],
        None,
        true,
    )
    .await
}

#[tauri::command]
pub(crate) async fn admin_bind(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    student_no: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let id = validate_student_no(&student_no)?;
    request(
        &app,
        &state,
        Method::POST,
        "/admin/api/admins",
        &[],
        Some(json!({ "studentNo": id })),
        false,
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn admin_unbind(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let id = validate_student_no(&stu_id)?;
    request(
        &app,
        &state,
        Method::DELETE,
        &format!("/admin/api/admins/{id}"),
        &[],
        None,
        false,
    )
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unwraps_data_envelopes_only_when_present() {
        assert_eq!(
            payload(json!({"code": 200, "data": {"items": [1]}})),
            json!({"items": [1]})
        );
        assert_eq!(
            payload(json!({"items": [1], "total": 1})),
            json!({"items": [1], "total": 1})
        );
        assert_eq!(payload(json!({"data": null})), json!({"data": null}));
    }

    #[test]
    fn validates_student_numbers_before_they_reach_a_path() {
        assert_eq!(
            validate_student_no(" 2244113205 ").as_deref(),
            Ok("2244113205")
        );
        for bad in ["", "abc", "2244/113205", "123", "1".repeat(33).as_str()] {
            assert!(validate_student_no(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn validates_token_prefixes_before_they_reach_a_path() {
        assert_eq!(token_prefix(" abcd1234 ").as_deref(), Ok("abcd1234"));
        for bad in ["", "abc/def", "a b", &"a".repeat(129)] {
            assert!(token_prefix(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn limits_search_terms_and_blank_queries_stay_unset() {
        assert_eq!(search_term(None).unwrap(), None);
        assert_eq!(search_term(Some("  ".into())).unwrap(), None);
        assert_eq!(
            search_term(Some(" 梧桐 ".into())).unwrap().as_deref(),
            Some("梧桐")
        );
        assert!(search_term(Some("x".repeat(MAX_QUERY_CHARS + 1))).is_err());
    }

    #[test]
    fn status_errors_prefer_the_server_envelope_reason() {
        assert_eq!(
            status_error(StatusCode::BAD_REQUEST, &json!({"message": "学号已被禁用"})),
            "学号已被禁用"
        );
        assert_eq!(
            status_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &json!({"error": "数据库繁忙"})
            ),
            "数据库繁忙"
        );
        // No readable reason: keep the existing status-code message.
        assert_eq!(
            status_error(StatusCode::INTERNAL_SERVER_ERROR, &json!({"code": 1})),
            "社区服务请求失败（HTTP 500）"
        );
    }
}
