//! 社区接口调试面板。
//!
//! 面板只做两件事：
//! - 用当前账号 `sites["profile"].token` 作为 `campusCredential` 注入登录请求；
//! - 把登录接口返回的 `accessToken` 暂存在本进程，供后续 Bearer 请求使用。
//!
//! `accessToken` 不落盘、不进日志；返回给页面的响应体与响应头都会把完整
//! token 替换成 `****abcd`。关闭面板时页面调用 `http_panel_clear` 清空。

use crate::{accounts, commands::session, context::LoginContext, identity::auth};
use reqwest::{header::HeaderMap, Client, Method};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, WebviewWindow};

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BODY: usize = 2 * 1024 * 1024;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

#[derive(Default)]
pub struct State {
    access_token: Mutex<Option<String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequestInput {
    pub method: String,
    pub url: String,
    #[serde(default)]
    pub body: Option<String>,
    /// Header pairs exactly as typed; `{{accessToken}}` and
    /// `{{campusCredential}}` are resolved here, never stored by the page.
    #[serde(default)]
    pub headers: Vec<(String, String)>,
    /// Legacy shortcut kept for older callers: `none` / `campus` / `bearer`.
    #[serde(default)]
    pub inject: Option<String>,
    /// Store `accessToken` from the response in memory.
    #[serde(default)]
    pub capture_token: bool,
    /// Keep a 3xx response visible instead of following it.
    #[serde(default)]
    pub follow_redirects: Option<bool>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub content_type: String,
    pub duration_ms: u64,
    /** Last four digits only; never the full token. */
    pub credential: Option<String>,
    pub access_token: Option<String>,
    /// True when the panel logged in automatically to obtain accessToken.
    pub auto_login: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenInfo {
    pub id: String,
    pub label: String,
    pub masked: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefreshedProfile {
    pub masked: String,
    /// Unix seconds from the JWT `exp` claim.
    pub expires_at: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelStatus {
    pub credential: Option<String>,
    pub access_token: Option<String>,
    pub tokens: Vec<TokenInfo>,
}

fn last4(token: &str) -> String {
    let trimmed = token.trim();
    let start = trimmed.len().saturating_sub(4);
    format!("****{}", &trimmed[start..])
}

/// The profile credential must come from the shared session layer so an
/// expired JWT is renewed before the panel sends it as `campusCredential`.
async fn valid_profile(
    app: &AppHandle,
    app_state: &tauri::State<'_, crate::AppState>,
) -> Result<crate::commands::session::ProfileCredential, String> {
    crate::commands::session::profile_credential(app, app_state).await
}

/// Saved value for one template marker. The 学籍 markers are resolved earlier
/// through `valid_profile`, which already renews an expired JWT.
fn marker_value(account: &accounts::Account, marker: &str) -> Option<String> {
    match marker {
        "{{campusToken}}" => Some(account.token.clone()),
        "{{portalToken}}" => account
            .sites
            .get("portal")
            .and_then(|site| site.token.clone()),
        "{{couponToken}}" => account
            .sites
            .get("coupon")
            .and_then(|site| site.token.clone()),
        "{{lmsCookie}}" => account
            .sites
            .get("lms")
            .and_then(|site| site.cookies.clone()),
        _ => None,
    }
}

/// True when a template credential is absent, empty or visibly expired. A
/// cookie jar is not a JWT, so only its presence can be checked locally.
fn marker_needs_renewal(marker: &str, value: Option<&str>) -> bool {
    let Some(value) = value.map(str::trim).filter(|value| !value.is_empty()) else {
        return true;
    };
    marker != "{{lmsCookie}}" && session::jwt_expired(value)
}

/// Name the credential a failed renewal needs, so the page never tells the
/// user to open some other page instead.
fn renew_failure(label: &str, error: String) -> String {
    let hint = if error.contains("未保存密码") || error.contains("无法自动登录") {
        "需要保存密码"
    } else if error.contains("手动")
        || error.contains("验证码")
        || error.contains("二次验证")
        || error.contains("MFA")
    {
        "需要完成验证码或二次验证"
    } else if error.contains("学籍") {
        "需要学籍授权"
    } else {
        "需要保存密码或完成验证码/二次验证"
    };
    format!("缺少{label}，自动续期失败（{hint}）：{error}")
}

fn json_object(body: Option<&str>) -> Result<serde_json::Map<String, Value>, String> {
    let raw = body.unwrap_or("").trim();
    if raw.is_empty() {
        return Ok(serde_json::Map::new());
    }
    let value: Value =
        serde_json::from_str(raw).map_err(|_| "请求体不是有效的 JSON".to_string())?;
    value
        .as_object()
        .cloned()
        .ok_or_else(|| "请求体必须是 JSON 对象".to_string())
}

/// Replace every occurrence of a secret and every `accessToken` field value.
fn redact(value: &mut Value, secrets: &[String]) {
    match value {
        Value::Object(object) => {
            for (key, item) in object.iter_mut() {
                if key.eq_ignore_ascii_case("accessToken") {
                    if let Some(token) = item.as_str().filter(|token| !token.is_empty()) {
                        *item = Value::String(last4(token));
                        continue;
                    }
                }
                redact(item, secrets);
            }
        }
        Value::Array(items) => {
            for item in items {
                redact(item, secrets);
            }
        }
        Value::String(text) => {
            for secret in secrets {
                if !secret.is_empty() && text.contains(secret) {
                    *text = text.replace(secret, &last4(secret));
                }
            }
        }
        _ => {}
    }
}

fn redact_text(mut text: String, secrets: &[String]) -> String {
    for secret in secrets {
        if !secret.is_empty() && text.contains(secret) {
            text = text.replace(secret, &last4(secret));
        }
    }
    text
}

fn capture_access_token(body: &str) -> Option<String> {
    let value: Value = serde_json::from_str(body).ok()?;
    let find = |node: &Value| {
        node.get("accessToken")
            .and_then(Value::as_str)
            .or_else(|| {
                node.get("data")
                    .and_then(|data| data.get("accessToken"))
                    .and_then(Value::as_str)
            })
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .map(str::to_string)
    };
    find(&value)
}

fn header_pairs(headers: &HeaderMap) -> Vec<(String, String)> {
    headers
        .iter()
        .map(|(name, value)| {
            let name = name.as_str().to_string();
            let value = if matches!(
                name.as_str(),
                "set-cookie" | "authorization" | "proxy-authorization"
            ) {
                "****".to_string()
            } else {
                value.to_str().unwrap_or_default().to_string()
            };
            (name, value)
        })
        .collect()
}

/// The community service issues `accessToken` only after a login request.
/// When a Bearer request needs one, log in once with the account's profile
/// token (the same `campusCredential` the login preset uses) and keep the
/// result in memory.
async fn auto_login(
    app: &AppHandle,
    app_state: &tauri::State<'_, crate::AppState>,
    url: &reqwest::Url,
) -> Result<String, String> {
    let test = url.path().starts_with("/api-test/");
    let login_path = if test {
        "/api-test/auth/login"
    } else {
        "/api/auth/login"
    };
    let register_path = if test {
        "/api-test/auth/register"
    } else {
        "/api/auth/register"
    };
    let mut base = url.clone();
    base.set_query(None);
    base.set_fragment(None);
    let credential = valid_profile(app, app_state).await?;
    let client = Client::builder()
        .timeout(TIMEOUT)
        .user_agent(crate::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建自动登录请求".to_string())?;
    let login_body = serde_json::json!({
        "studentNo": &credential.student_no,
        "campusCredential": &credential.token,
    });
    let register_body = serde_json::json!({
        "studentNo": &credential.student_no,
        "campusCredential": &credential.token,
        "privacyAccepted": true,
    });
    let post = |path: &'static str, body: Value| {
        let client = client.clone();
        let mut target = base.clone();
        target.set_path(path);
        async move {
            let response = client
                .post(target)
                .json(&body)
                .send()
                .await
                .map_err(|_| "自动登录社区服务失败，请检查服务地址".to_string())?;
            let status = response.status();
            let text = response.text().await.unwrap_or_default();
            Ok::<_, String>((status, text))
        }
    };

    let (mut status, mut text) = post(login_path, login_body.clone()).await?;
    // New accounts must register first; the login endpoint returns 404 for them.
    if status.as_u16() == 404 {
        let (register_status, register_text) = post(register_path, register_body).await?;
        match register_status.as_u16() {
            200 | 201 | 409 => {}
            400 | 401 | 403 => {
                return Err(format!(
                    "自动注册社区账号失败（HTTP {}）",
                    register_status.as_u16()
                ))
            }
            _ => {
                return Err(format!(
                    "自动注册社区账号失败（HTTP {}）",
                    register_status.as_u16()
                ))
            }
        }
        if let Some(token) = capture_access_token(&register_text) {
            return Ok(token);
        }
        let (login_status, login_text) = post(login_path, login_body).await?;
        status = login_status;
        text = login_text;
    }
    if !status.is_success() {
        let message = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|value| {
                value
                    .get("message")
                    .or_else(|| value.get("error"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            })
            .unwrap_or_else(|| format!("HTTP {}", status.as_u16()));
        return Err(format!("自动登录社区服务失败：{message}"));
    }
    capture_access_token(&text).ok_or_else(|| "自动登录没有返回 accessToken".to_string())
}

async fn token_infos(
    ctx: &LoginContext,
    state: &tauri::State<'_, State>,
    profile_token: Option<String>,
) -> Vec<TokenInfo> {
    let account = ctx.snapshot().await.ok().map(|snapshot| snapshot.account);
    let mut infos = Vec::new();
    for (id, label, value) in [
        ("profileToken", "学籍 token", profile_token),
        (
            "campusToken",
            "校园业务 token",
            account.as_ref().map(|a| a.token.clone()),
        ),
        (
            "portalToken",
            "一网通办 token",
            account
                .as_ref()
                .and_then(|a| a.sites.get("portal").and_then(|site| site.token.clone())),
        ),
        (
            "couponToken",
            "加餐券 token",
            account
                .as_ref()
                .and_then(|a| a.sites.get("coupon").and_then(|site| site.token.clone())),
        ),
    ] {
        let value = value
            .map(|token| token.trim().to_string())
            .filter(|token| !token.is_empty());
        infos.push(TokenInfo {
            id: id.into(),
            label: label.into(),
            masked: value.map(|token| last4(&token)),
        });
    }
    let access = state
        .access_token
        .lock()
        .ok()
        .and_then(|token| token.clone());
    infos.push(TokenInfo {
        id: "accessToken".into(),
        label: "社区 accessToken".into(),
        masked: access.map(|token| last4(&token)),
    });
    infos
}

/// Re-run the 学籍档案 OAuth with the saved password and persist the new JWT
/// under `sites["profile"]`. Returns the masked token and its expiry so the
/// page can prove the stored token actually changed.
#[tauri::command]
pub(crate) async fn http_panel_refresh_profile(
    window: WebviewWindow,
    app: AppHandle,
    app_state: tauri::State<'_, crate::AppState>,
) -> Result<RefreshedProfile, String> {
    crate::main_only(&window)?;
    let ctx = app_state.login();
    let creds = ctx.credentials().await?;
    let password = creds
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动登录学籍档案")?;
    let visitor = crate::device_visitor(&app)?;
    let (cookies, token, system_type) =
        auth::hello_login(&creds.username, password.as_str(), &visitor).await?;
    let expires_at =
        crate::commands::session::jwt_exp(&token).ok_or("学籍登录没有返回可用的 JWT")?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0);
    if expires_at <= now {
        return Err("学籍登录返回的 token 已过期，请稍后重试".into());
    }
    ctx.set_site(
        &creds.account_id,
        creds.generation,
        "profile",
        accounts::SiteSession {
            cookies: Some(cookies),
            token: Some(token.clone()),
            system_type: Some(system_type),
        },
        None,
    )
    .await?;
    Ok(RefreshedProfile {
        masked: last4(&token),
        expires_at,
    })
}

/// Read an API document the user picked with the native dialog. Parsing happens
/// in the frontend so API changes need neither a rebuild nor a restart.
#[tauri::command]
pub(crate) fn http_panel_read_doc(window: WebviewWindow, path: String) -> Result<String, String> {
    crate::main_only(&window)?;
    let file = std::path::PathBuf::from(path);
    let extension = file
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if extension != "json" {
        return Err("只支持 JSON 格式的 API 文档".into());
    }
    let metadata = std::fs::metadata(&file).map_err(|_| "读取文档失败：文件不存在".to_string())?;
    if !metadata.is_file() {
        return Err("请选择一个 API 文档文件".into());
    }
    if metadata.len() > 4 * 1024 * 1024 {
        return Err("API 文档超过 4 MB".into());
    }
    std::fs::read_to_string(&file).map_err(|_| "读取文档失败，请确认文件为 UTF-8 编码".to_string())
}

#[tauri::command]
pub(crate) async fn http_panel_status(
    window: WebviewWindow,
    app: AppHandle,
    state: tauri::State<'_, State>,
    app_state: tauri::State<'_, crate::AppState>,
) -> Result<PanelStatus, String> {
    crate::main_only(&window)?;
    let ctx = app_state.login();
    let profile = valid_profile(&app, &app_state).await.ok();
    let credential = profile.as_ref().map(|value| last4(&value.token));
    let access = state
        .access_token
        .lock()
        .ok()
        .and_then(|token| token.clone())
        .map(|token| last4(&token));
    Ok(PanelStatus {
        credential,
        access_token: access,
        tokens: token_infos(ctx, &state, profile.map(|value| value.token)).await,
    })
}

#[tauri::command]
pub(crate) fn http_panel_clear(
    window: WebviewWindow,
    state: tauri::State<'_, State>,
) -> Result<(), String> {
    crate::main_only(&window)?;
    if let Ok(mut token) = state.access_token.lock() {
        *token = None;
    }
    Ok(())
}

#[tauri::command]
pub(crate) async fn http_panel_request(
    window: WebviewWindow,
    app: AppHandle,
    state: tauri::State<'_, State>,
    app_state: tauri::State<'_, crate::AppState>,
    input: RequestInput,
) -> Result<PanelResponse, String> {
    crate::main_only(&window)?;
    let ctx = app_state.login();
    let method = Method::from_bytes(input.method.trim().to_uppercase().as_bytes())
        .map_err(|_| "不支持的 HTTP 方法".to_string())?;
    let url = reqwest::Url::parse(input.url.trim()).map_err(|_| "请求地址无效".to_string())?;
    if !matches!(url.scheme(), "http" | "https")
        || url.username() != ""
        || url.password().is_some()
        || url.host_str().is_none()
    {
        return Err("只支持不带账号密码的 HTTP / HTTPS 地址".into());
    }
    let inject = input.inject.as_deref().unwrap_or("none");
    if !matches!(inject, "none" | "campus" | "bearer") {
        return Err("注入方式无效".into());
    }

    let mut secrets: Vec<String> = Vec::new();
    let mut body_text = input.body.unwrap_or_default();
    let mut headers = input.headers;

    // The 学籍 token expires; a marker must never inject a stale one.
    let uses_profile = body_text.contains("{{campusCredential}}")
        || body_text.contains("{{profileToken}}")
        || headers.iter().any(|(_, value)| {
            value.contains("{{campusCredential}}") || value.contains("{{profileToken}}")
        });
    let profile_token = if uses_profile {
        let token = valid_profile(&app, &app_state)
            .await
            .map_err(|error| format!("缺少学籍 token（学籍授权），自动续期失败：{error}"))?;
        secrets.push(token.token.clone());
        Some(token.token)
    } else {
        None
    };
    if let Some(token) = &profile_token {
        body_text = body_text.replace("{{campusCredential}}", token);
        body_text = body_text.replace("{{profileToken}}", token);
        for (_, header) in headers.iter_mut() {
            *header = header.replace("{{campusCredential}}", token);
            *header = header.replace("{{profileToken}}", token);
        }
    }

    // Resolve system markers only when the request actually uses them. A
    // missing or visibly expired credential is renewed once through the shared
    // session layer, then re-read from the refreshed account snapshot.
    let mut account = ctx.snapshot().await.ok().map(|snapshot| snapshot.account);
    let marker_tokens: [(&str, &str, session::Service); 4] = [
        ("{{campusToken}}", "校园业务 token", session::Service::Main),
        (
            "{{portalToken}}",
            "一网通办 token",
            session::Service::Portal,
        ),
        ("{{couponToken}}", "加餐券 token", session::Service::Coupon),
        ("{{lmsCookie}}", "思源学堂会话", session::Service::Lms),
    ];
    let mut renewed: Vec<session::Service> = Vec::new();
    for (marker, label, service) in marker_tokens {
        let used =
            body_text.contains(marker) || headers.iter().any(|(_, value)| value.contains(marker));
        if !used {
            continue;
        }
        let mut value = account
            .as_ref()
            .and_then(|account| marker_value(account, marker));
        if marker_needs_renewal(marker, value.as_deref()) && !renewed.contains(&service) {
            let seen = Some(ctx.revision(service.key()));
            session::renew(&app, &app_state, service, seen)
                .await
                .map_err(|error| renew_failure(label, error))?;
            renewed.push(service);
            account = ctx.snapshot().await.ok().map(|snapshot| snapshot.account);
            value = account
                .as_ref()
                .and_then(|account| marker_value(account, marker));
        }
        let token = value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("缺少{label}，自动续期后仍不可用"))?;
        body_text = body_text.replace(marker, &token);
        for (_, header) in headers.iter_mut() {
            *header = header.replace(marker, &token);
        }
        secrets.push(token);
    }
    let uses_access = body_text.contains("{{accessToken}}")
        || headers
            .iter()
            .any(|(_, value)| value.contains("{{accessToken}}"));
    let mut auto_login_used = false;
    let access = if uses_access {
        let existing = state
            .access_token
            .lock()
            .ok()
            .and_then(|token| token.clone());
        let token = match existing {
            Some(token) => token,
            None => {
                let token = auto_login(&app, &app_state, &url).await?;
                if let Ok(mut stored) = state.access_token.lock() {
                    *stored = Some(token.clone());
                }
                auto_login_used = true;
                token
            }
        };
        secrets.push(token.clone());
        Some(token)
    } else {
        None
    };
    if let Some(token) = &access {
        body_text = body_text.replace("{{accessToken}}", token);
        for (_, value) in headers.iter_mut() {
            *value = value.replace("{{accessToken}}", token);
        }
    }

    let mut bearer = None;
    match inject {
        "campus" => {
            let token = valid_profile(&app, &app_state).await?.token;
            if body_text.len() > MAX_BODY {
                return Err("请求体过大".into());
            }
            let mut object = json_object(Some(&body_text))?;
            object.insert("campusCredential".into(), Value::String(token.clone()));
            body_text = Value::Object(object).to_string();
            secrets.push(token);
        }
        "bearer" => {
            let existing = state
                .access_token
                .lock()
                .ok()
                .and_then(|token| token.clone());
            let token = match existing {
                Some(token) => token,
                None => {
                    let token = auto_login(&app, &app_state, &url).await?;
                    if let Ok(mut stored) = state.access_token.lock() {
                        *stored = Some(token.clone());
                    }
                    auto_login_used = true;
                    token
                }
            };
            bearer = Some(token.clone());
            secrets.push(token);
        }
        _ => {}
    }
    if body_text.len() > MAX_BODY {
        return Err("请求体过大".into());
    }

    let redirect = if input.follow_redirects.unwrap_or(true) {
        reqwest::redirect::Policy::limited(10)
    } else {
        reqwest::redirect::Policy::none()
    };
    let client = Client::builder()
        .timeout(TIMEOUT)
        .user_agent(crate::network::USER_AGENT)
        .redirect(redirect)
        .build()
        .map_err(|_| "无法创建请求".to_string())?;
    let mut request = client.request(method, url);
    if !body_text.trim().is_empty() {
        request = request.body(body_text.clone());
    }
    let mut has_content_type = false;
    for (name, value) in &headers {
        let name = name.trim();
        if name.is_empty() {
            continue;
        }
        if name.eq_ignore_ascii_case("content-type") {
            has_content_type = true;
        }
        let header_name = reqwest::header::HeaderName::from_bytes(name.as_bytes())
            .map_err(|_| format!("请求头名称无效：{name}"))?;
        let header_value = reqwest::header::HeaderValue::from_str(value)
            .map_err(|_| "请求头内容无效".to_string())?;
        request = request.header(header_name, header_value);
    }
    if !body_text.trim().is_empty() && !has_content_type {
        request = request.header("Content-Type", "application/json");
    }
    if let Some(token) = bearer {
        request = request.bearer_auth(token);
    }
    let started = Instant::now();
    let response = request
        .send()
        .await
        .map_err(|_| "请求失败，请检查地址与服务是否启动".to_string())?;
    let duration_ms = started.elapsed().as_millis() as u64;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_string();
    let headers = header_pairs(response.headers());
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "响应读取失败".to_string())?;
    if bytes.len() > MAX_RESPONSE {
        return Err("响应超过 4 MB，已停止展示".into());
    }
    let mut body = String::from_utf8_lossy(&bytes).into_owned();

    if input.capture_token {
        if let Some(token) = capture_access_token(&body) {
            if let Ok(mut stored) = state.access_token.lock() {
                *stored = Some(token.clone());
            }
            secrets.push(token);
        }
    }

    // Redact before anything leaves this command.
    let mut parsed = serde_json::from_str::<Value>(&body).ok();
    if let Some(value) = parsed.as_mut() {
        redact(value, &secrets);
        body = serde_json::to_string(value).unwrap_or(body);
    } else {
        body = redact_text(body, &secrets);
    }
    let headers = headers
        .into_iter()
        .map(|(name, value)| (name, redact_text(value, &secrets)))
        .collect();
    let access = state
        .access_token
        .lock()
        .ok()
        .and_then(|token| token.clone())
        .map(|token| last4(&token));

    Ok(PanelResponse {
        status,
        headers,
        body,
        content_type,
        duration_ms,
        credential: valid_profile(&app, &app_state)
            .await
            .ok()
            .map(|credential| last4(&credential.token)),
        access_token: access,
        auto_login: auto_login_used,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn masks_everything_but_the_last_four() {
        assert_eq!(last4("abcdef123456"), "****3456");
        assert_eq!(last4("abc"), "****abc");
    }

    #[test]
    fn captures_access_token_from_root_or_data() {
        assert_eq!(
            capture_access_token(r#"{"accessToken":"a.b.c"}"#).as_deref(),
            Some("a.b.c")
        );
        assert_eq!(
            capture_access_token(r#"{"data":{"accessToken":"x.y.z"}}"#).as_deref(),
            Some("x.y.z")
        );
        assert!(capture_access_token(r#"{"accessToken":""}"#).is_none());
        assert!(capture_access_token("not json").is_none());
    }

    #[test]
    fn redacts_tokens_in_objects_arrays_and_text() {
        let mut value = json!({
            "accessToken": "secret-token",
            "nested": {"campusCredential": "campus-secret"},
            "list": ["before campus-secret after", 42]
        });
        redact(
            &mut value,
            &["secret-token".to_string(), "campus-secret".to_string()],
        );
        assert_eq!(value["accessToken"], "****oken");
        assert_eq!(value["nested"]["campusCredential"], "****cret");
        assert_eq!(value["list"][0], "before ****cret after");
        assert_eq!(value["list"][1], 42);
    }

    #[test]
    fn headers_never_echo_cookies_or_authorization() {
        let mut headers = HeaderMap::new();
        headers.insert("set-cookie", "session=abc".parse().unwrap());
        headers.insert("authorization", "Bearer abc".parse().unwrap());
        headers.insert("content-type", "application/json".parse().unwrap());
        let pairs = header_pairs(&headers);
        assert!(pairs
            .iter()
            .any(|(name, value)| name == "set-cookie" && value == "****"));
        assert!(pairs
            .iter()
            .any(|(name, value)| name == "authorization" && value == "****"));
        assert!(pairs
            .iter()
            .any(|(name, value)| name == "content-type" && value == "application/json"));
    }

    #[test]
    fn missing_or_expired_credentials_ask_for_one_renewal() {
        use base64::Engine;
        let jwt = |exp: i64| {
            let payload = serde_json::to_vec(&json!({ "exp": exp })).unwrap();
            format!(
                "x.{}.y",
                base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(payload)
            )
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs() as i64;
        // Missing or blank values need renewal.
        assert!(marker_needs_renewal("{{campusToken}}", None));
        assert!(marker_needs_renewal("{{portalToken}}", Some("   ")));
        // A non-JWT value cannot be judged locally, so presence is enough.
        assert!(!marker_needs_renewal(
            "{{couponToken}}",
            Some("plain-token")
        ));
        // An expired JWT is visibly stale; a fresh one is not.
        assert!(marker_needs_renewal(
            "{{campusToken}}",
            Some(jwt(now - 60).as_str())
        ));
        assert!(!marker_needs_renewal(
            "{{campusToken}}",
            Some(jwt(now + 3600).as_str())
        ));
        // A cookie jar is not a JWT.
        assert!(!marker_needs_renewal(
            "{{lmsCookie}}",
            Some("JSESSIONID=abc")
        ));
    }

    #[test]
    fn renewal_errors_name_the_missing_credential() {
        let password = renew_failure("校园业务 token", "此账号未保存密码，无法自动登录".into());
        assert!(password.contains("缺少校园业务 token"));
        assert!(password.contains("保存密码"));
        let captcha = renew_failure("一网通办 token", "校园会话需要手动重新登录".into());
        assert!(captcha.contains("验证码"));
    }

    #[test]
    fn credential_injection_requires_an_object_body() {
        assert!(json_object(Some("[]")).is_err());
        assert!(json_object(Some("null")).is_err());
        assert!(json_object(Some("not json")).is_err());
        assert_eq!(json_object(Some("{}")).unwrap().len(), 0);
    }
}
