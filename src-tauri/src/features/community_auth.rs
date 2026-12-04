//! 社区中心登录（ApiHub）。
//!
//! ApiHub 用校园身份登录：当前账号的完整学号加学籍档案（Hello）token，没有
//! 独立的社区密码。签发的 accessToken 只保存在本机 vault 的
//! `sites["community"]` 里，按校园账号隔离；它不会返回给页面，也不写日志。
//! 每次进入社区中心都用 `GET /api/me` 校验一次，401 时清掉本地登录态。

use crate::{accounts::SiteSession, network::AccessMode, state::AppState};
use reqwest::StatusCode;
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use tauri::{AppHandle, State, WebviewWindow};

/// Public fallback, used when no entrypoints file exists or neither the campus
/// address nor a WebVPN session is usable.
const CLOUD_BASE: &str = "https://api.xjtu-launcher.cn/";
const SERVICE: &str = "community";
const TIMEOUT: Duration = Duration::from_secs(20);
/// A campus probe is a single TCP handshake; waiting longer only delays the
/// fallback for users who are off campus.
const PROBE_TIMEOUT: Duration = Duration::from_millis(400);
const PROBE_OK_TTL: Duration = Duration::from_secs(60);
/// Failures are cached briefly too, so an off-campus page does not pay 400 ms
/// on every request, but a short-lived outage cannot pin the wrong route.
const PROBE_FAIL_TTL: Duration = Duration::from_secs(15);
/// Status checks run as the page opens; a shorter budget keeps the gate from
/// hanging when ApiHub is unreachable.
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_BODY: usize = 128 * 1024;
const MAX_NICKNAME_CHARS: usize = 24;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommunityAuth {
    pub logged_in: bool,
    pub student_no: Option<String>,
    pub nickname: Option<String>,
    /// ApiHub 还没有这个学号的账号，页面改为显示注册表单。
    pub needs_register: bool,
    /// 本机是否已经绑定校园账号；没有时页面引导去账号设置。
    pub has_account: bool,
    /// 预建账号首次登录前必须先同意条款（登录返回 HTTP 428）。
    pub needs_privacy_consent: bool,
    /// 这是 ApiHub 预建的账号，还没有完成首次登录。
    pub seeded: bool,
}

impl CommunityAuth {
    fn signed_out(has_account: bool) -> Self {
        Self {
            logged_in: false,
            student_no: None,
            nickname: None,
            needs_register: false,
            has_account,
            needs_privacy_consent: false,
            seeded: false,
        }
    }

    fn signed_in(student_no: String, nickname: Option<String>) -> Self {
        Self {
            logged_in: true,
            student_no: Some(student_no),
            nickname,
            needs_register: false,
            has_account: true,
            needs_privacy_consent: false,
            seeded: false,
        }
    }

    fn unregistered(student_no: String) -> Self {
        Self {
            logged_in: false,
            student_no: Some(student_no),
            nickname: None,
            needs_register: true,
            has_account: true,
            needs_privacy_consent: false,
            seeded: false,
        }
    }

    /// Signed out while a campus account exists: the page can still show the
    /// masked student number and, when the lookup knows it, the nickname.
    fn pending(student_no: Option<String>, nickname: Option<String>, seeded: bool) -> Self {
        Self {
            logged_in: false,
            student_no,
            nickname,
            needs_register: false,
            has_account: true,
            needs_privacy_consent: false,
            seeded,
        }
    }

    /// ApiHub refused the first login of a prebuilt account until the terms
    /// are accepted (HTTP 428). The page keeps the student number and asks for
    /// consent before retrying.
    fn privacy_required(student_no: String) -> Self {
        Self {
            logged_in: false,
            student_no: Some(student_no),
            nickname: None,
            needs_register: false,
            has_account: true,
            needs_privacy_consent: true,
            seeded: true,
        }
    }
}

struct Credential {
    account_id: String,
    generation: u64,
    student_no: String,
    /// 学籍档案 OAuth token；只在后台使用，不返回页面。
    profile_token: String,
}

/// Where one ApiHub request goes. `base` always ends in a slash so callers can
/// append `api/...` directly; `resolve` overrides DNS for the campus address
/// without relaxing TLS verification; `cookie` is the saved WebVPN session.
#[derive(Clone)]
pub(crate) struct Endpoint {
    base: String,
    resolve: Option<(String, SocketAddr)>,
    cookie: Option<String>,
}

impl Endpoint {
    fn cloud() -> Self {
        Self {
            base: CLOUD_BASE.to_string(),
            resolve: None,
            cookie: None,
        }
    }

    pub(crate) fn url(&self, path: &str) -> String {
        format!("{}{}", self.base, path.trim_start_matches('/'))
    }
}

fn trailing_slash(mut base: String) -> String {
    if !base.ends_with('/') {
        base.push('/');
    }
    base
}

fn cached_probes() -> &'static Mutex<HashMap<String, (bool, Instant)>> {
    static PROBES: OnceLock<Mutex<HashMap<String, (bool, Instant)>>> = OnceLock::new();
    PROBES.get_or_init(|| Mutex::new(HashMap::new()))
}

/// One TCP handshake decides whether the campus address is reachable. Results
/// are cached per process: successes for a minute, failures for a shorter
/// window so leaving campus is noticed quickly.
async fn campus_reachable(host: &str, address: SocketAddr) -> bool {
    let key = format!("{host}:{}", address.port());
    if let Ok(probes) = cached_probes().lock() {
        if let Some((reachable, checked)) = probes.get(&key) {
            let ttl = if *reachable {
                PROBE_OK_TTL
            } else {
                PROBE_FAIL_TTL
            };
            if checked.elapsed() < ttl {
                return *reachable;
            }
        }
    }
    let reachable = tokio::time::timeout(PROBE_TIMEOUT, tokio::net::TcpStream::connect(address))
        .await
        .is_ok_and(|result| result.is_ok());
    if let Ok(mut probes) = cached_probes().lock() {
        probes.insert(key, (reachable, Instant::now()));
        // The cloud may move the campus address; drop old keys so the map
        // cannot grow for the lifetime of the process.
        probes.retain(|_, (_, checked)| checked.elapsed() < PROBE_OK_TTL);
    }
    reachable
}

fn campus_address(campus: &crate::entrypoints::Campus) -> Option<SocketAddr> {
    let host = campus.host.trim();
    if host.is_empty() || campus.port == 0 {
        return None;
    }
    let ip = campus.address.trim().parse::<IpAddr>().ok()?;
    Some(SocketAddr::new(ip, campus.port))
}

/// The saved WebVPN portal session. It is registered alongside the direct
/// login, so either route can be used when the other one cannot be reached; an
/// older account only has the WebVPN-mode jar. A missing or unreadable session
/// skips this level; no login is started here.
async fn webvpn_cookie(state: &State<'_, AppState>) -> Option<String> {
    let snapshot = state.login().snapshot().await.ok()?;
    let account = &snapshot.account;
    let cookies = account
        .webvpn_cookies
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            (account.mode == AccessMode::Webvpn && !account.cookies.trim().is_empty())
                .then(|| account.cookies.trim().to_string())
        })?;
    cookie_store::serde::json::load(cookies.as_bytes()).ok()?;
    Some(cookies)
}

/// Ordered fallback chain: campus direct, then WebVPN, then the public
/// endpoint. The cloud is always the last entry, so a request that fails on a
/// nearer entry can still be served. Logs only which entries exist, never the
/// token, cookie or identity.
pub(crate) async fn endpoint_chain(app: &AppHandle, state: &State<'_, AppState>) -> Vec<Endpoint> {
    let mut chain = Vec::with_capacity(3);
    let entrypoints = match crate::storage::path(app, "state/entrypoints.json") {
        Ok(path) => crate::entrypoints::load(&path).await,
        Err(_) => None,
    };

    if let Some(entrypoints) = entrypoints {
        if let Some(campus) = entrypoints.campus.as_ref() {
            match campus_address(campus) {
                Some(address) => {
                    if campus_reachable(campus.host.trim(), address).await {
                        eprintln!(
                            "community api: campus {}:{} reachable",
                            campus.host.trim(),
                            address.port()
                        );
                        chain.push(Endpoint {
                            base: trailing_slash(format!(
                                "https://{}:{}",
                                campus.host.trim(),
                                address.port()
                            )),
                            resolve: Some((campus.host.trim().to_string(), address)),
                            cookie: None,
                        });
                    } else {
                        eprintln!("community api: campus unreachable");
                    }
                }
                None => eprintln!("community api: campus entry unusable"),
            }
        }
        if let Some(webvpn) = entrypoints.webvpn.as_ref() {
            let base = webvpn.base.trim();
            if base.is_empty() {
                eprintln!("community api: empty webvpn entry");
            } else {
                match webvpn_cookie(state).await {
                    Some(cookie) => {
                        eprintln!("community api: webvpn session available");
                        chain.push(Endpoint {
                            base: trailing_slash(base.to_string()),
                            resolve: None,
                            cookie: Some(cookie),
                        });
                    }
                    None => eprintln!("community api: webvpn session unavailable"),
                }
            }
        }
    }

    chain.push(Endpoint::cloud());
    chain
}

/// Only a JSON object or array is a real ApiHub answer. An expired WebVPN
/// session answers with its login page at HTTP 200, and an empty or malformed
/// body carries no data, so neither may count as a hit.
fn trusted_json(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(bytes)
        .ok()
        .filter(|value| value.is_object() || value.is_array())
}

/// Sends the request built by `build` to the first entry in `endpoints` that
/// answers. A connection that never opened certainly never reached the server,
/// so every method may move on; a timeout is only retried for idempotent
/// requests, because a write may already have been applied. A non-JSON body
/// (proxy login page, empty 204, malformed payload) is treated as a miss so the
/// next entry gets a chance instead of passing off a login page as success.
/// `require_json` 为 true 表示读请求：只有可信 JSON 才算命中，代理登录页或空体会继续降级。
/// 写请求传 false：一旦拿到任何响应就返回，避免在下一级重复执行写操作。
pub(crate) async fn send_on_chain(
    endpoints: &[Endpoint],
    retry_timeouts: bool,
    require_json: bool,
    build: impl Fn(&Endpoint) -> Result<reqwest::RequestBuilder, String>,
) -> Result<(StatusCode, Value), String> {
    let mut last = "无法连接社区服务，请稍后重试".to_string();
    for (index, endpoint) in endpoints.iter().enumerate() {
        let request = match build(endpoint) {
            Ok(request) => request,
            Err(message) => {
                last = message;
                continue;
            }
        };
        let response = match request.send().await {
            Ok(response) => response,
            Err(error) => {
                let retryable = error.is_connect() || (retry_timeouts && error.is_timeout());
                if !retryable {
                    return Err("无法连接社区服务，请稍后重试".to_string());
                }
                eprintln!(
                    "community api: entry #{} {} failed, falling back",
                    index,
                    if error.is_connect() {
                        "connect"
                    } else {
                        "timeout"
                    }
                );
                continue;
            }
        };
        let status = response.status();
        let bytes = crate::network::limited_bytes(response, MAX_BODY).await?;
        let body = trusted_json(&bytes);

        // 写请求：拿到任何响应就结束，绝不因为状态码或响应体形态降级，避免重复执行。
        if !require_json {
            if index > 0 {
                eprintln!("community api: request served by fallback entry #{index}");
            }
            return Ok((status, body.unwrap_or(Value::Null)));
        }

        // 读请求：4xx 是业务答复（如 404 没有这个组织），原样返回给调用方；
        // 只有 5xx 才视为这一级不可用，继续尝试下一级。
        if status.is_client_error() {
            if index > 0 {
                eprintln!("community api: request served by fallback entry #{index}");
            }
            return Ok((status, body.unwrap_or(Value::Null)));
        }
        if status.is_server_error() {
            eprintln!(
                "community api: entry #{} answered HTTP {}, falling back",
                index,
                status.as_u16()
            );
            last = format!("社区服务返回了非预期数据（HTTP {}）", status.as_u16());
            continue;
        }

        if let Some(body) = body {
            if index > 0 {
                eprintln!("community api: request served by fallback entry #{index}");
            }
            return Ok((status, body));
        }
        eprintln!(
            "community api: entry #{} returned non-JSON (HTTP {}), falling back",
            index,
            status.as_u16()
        );
        last = format!("社区服务返回了非预期数据（HTTP {}）", status.as_u16());
    }
    Err(last)
}

pub(crate) fn client_with(
    timeout: Duration,
    endpoint: &Endpoint,
) -> Result<reqwest::Client, String> {
    let mut builder = reqwest::Client::builder()
        .timeout(timeout)
        .user_agent(crate::network::USER_AGENT);
    if let Some((host, address)) = &endpoint.resolve {
        builder = builder.resolve(host, *address);
    }
    if let Some(cookies) = &endpoint.cookie {
        let store = cookie_store::serde::json::load(cookies.as_bytes())
            .map_err(|_| "保存的校园会话损坏，请重新登录".to_string())?;
        builder = builder.cookie_provider(std::sync::Arc::new(
            reqwest_cookie_store::CookieStoreMutex::new(store),
        ));
    }
    builder
        .build()
        .map_err(|_| "无法创建社区服务连接".to_string())
}

fn client(endpoint: &Endpoint) -> Result<reqwest::Client, String> {
    client_with(TIMEOUT, endpoint)
}

fn envelope_data(body: &Value) -> Option<&Value> {
    body.get("data").filter(|data| !data.is_null())
}

fn access_token(body: &Value) -> Option<String> {
    envelope_data(body)?
        .get("accessToken")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
}

fn account_fields(body: &Value, fallback: &str) -> (String, Option<String>) {
    let data = envelope_data(body);
    let student_no = data
        .and_then(|data| data.get("studentNo"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(fallback)
        .to_string();
    let nickname = data
        .and_then(|data| data.get("nickname"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    (student_no, nickname)
}

/// `Ok(None)` means ApiHub rejected the token (401); a transport or server
/// error is `Err` so the caller can avoid logging the user out on a hiccup.
async fn me(
    token: &str,
    endpoints: &[Endpoint],
) -> Result<Option<(String, Option<String>)>, String> {
    let (status, body) = send_on_chain(endpoints, true, true, |endpoint| {
        Ok(client_with(CHECK_TIMEOUT, endpoint)?
            .get(endpoint.url("api/me"))
            .bearer_auth(token))
    })
    .await?;
    if status == StatusCode::UNAUTHORIZED {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(format!("社区登录校验失败（HTTP {}）", status.as_u16()));
    }
    let data = envelope_data(&body).ok_or("社区服务返回格式发生变化")?;
    let student_no = data
        .get("studentNo")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or("社区服务返回格式发生变化")?
        .to_string();
    let nickname = data
        .get("nickname")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(Some((student_no, nickname)))
}

/// What the registration lookup knows about one student number.
struct LookupOutcome {
    /// ApiHub already has an account for this student number.
    registered: bool,
    nickname: Option<String>,
    /// 预建账号还没有完成首次登录，也就没有同意过条款。
    seeded: bool,
}

fn lookup_seeded(body: &Value) -> bool {
    envelope_data(body)
        .and_then(|data| data.get("seeded"))
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// Whether ApiHub already has this student, and its nickname. The lookup is
/// unauthenticated by design: it decides whether the page shows registration
/// or "welcome back" before any sign-in attempt.
async fn lookup(student_no: &str, endpoints: &[Endpoint]) -> Result<LookupOutcome, String> {
    let (status, body) = send_on_chain(endpoints, false, true, |endpoint| {
        Ok(client_with(CHECK_TIMEOUT, endpoint)?
            .post(endpoint.url("api/auth/register/lookup"))
            .json(&json!({ "studentNo": student_no })))
    })
    .await?;
    if !status.is_success() {
        return Err(format!("查询社区账号失败（HTTP {}）", status.as_u16()));
    }
    let nickname = envelope_data(&body)
        .and_then(|data| data.get("nickname"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    let seeded = lookup_seeded(&body);
    Ok(LookupOutcome {
        // A seeded account exists even if ApiHub has not stored a nickname yet.
        registered: nickname.is_some() || seeded,
        nickname,
        seeded,
    })
}

/// Signed-out state enriched with the registration lookup. A lookup failure
/// leaves the page with a plain login button; the login call still decides.
async fn pending_status(student_no: Option<String>, endpoints: &[Endpoint]) -> CommunityAuth {
    let Some(student_no) = student_no else {
        return CommunityAuth::pending(None, None, false);
    };
    match lookup(&student_no, endpoints).await {
        Ok(lookup) if lookup.registered => {
            CommunityAuth::pending(Some(student_no), lookup.nickname, lookup.seeded)
        }
        Ok(_) => CommunityAuth::unregistered(student_no),
        Err(_) => CommunityAuth::pending(Some(student_no), None, false),
    }
}

async fn renew_profile(app: &AppHandle, state: &State<'_, AppState>) -> Result<(), String> {
    crate::commands::session::renew_profile_session(app, state, None)
        .await
        .map_err(|error| format!("学籍凭证已过期，自动续期失败：{error}"))
}

/// Resolves the campus identity ApiHub needs through the shared session layer,
/// which guarantees the profile token is present and not expired.
async fn credential(app: &AppHandle, state: &State<'_, AppState>) -> Result<Credential, String> {
    let valid = crate::commands::session::profile_credential(app, state).await?;
    Ok(Credential {
        account_id: valid.account_id,
        generation: valid.generation,
        student_no: valid.student_no,
        profile_token: valid.token,
    })
}

async fn store(
    state: &State<'_, AppState>,
    credential: &Credential,
    access_token: String,
) -> Result<(), String> {
    state
        .login()
        .set_site(
            &credential.account_id,
            credential.generation,
            SERVICE,
            SiteSession {
                cookies: None,
                token: Some(access_token),
                system_type: None,
            },
            None,
        )
        .await
}

async fn clear(state: &State<'_, AppState>, account_id: &str, generation: u64) {
    let _ = state
        .login()
        .patch_account(account_id, Some(generation), |account| {
            account.sites.remove(SERVICE);
            Ok(())
        })
        .await;
}

/// A rejected campus credential can be renewed once; everything else is final.
enum SignInError {
    Expired,
    Failed(String),
}

fn sign_in_message(error: SignInError) -> String {
    match error {
        SignInError::Expired => {
            "学籍凭证已失效，自动续期后仍被社区服务拒绝，请先在账号设置重新登录校园账号".into()
        }
        SignInError::Failed(message) => message,
    }
}

/// What an `/api/auth/login` HTTP status means, before any local state changes.
#[derive(Debug, PartialEq, Eq)]
enum SignInStep {
    SignedIn,
    Unregistered,
    /// A prebuilt account must accept the terms first (HTTP 428).
    PrivacyConsent,
    Expired,
    Conflict,
    Unexpected(u16),
}

fn sign_in_step(status: u16) -> SignInStep {
    match status {
        200 => SignInStep::SignedIn,
        404 => SignInStep::Unregistered,
        428 => SignInStep::PrivacyConsent,
        401 => SignInStep::Expired,
        409 => SignInStep::Conflict,
        code => SignInStep::Unexpected(code),
    }
}

async fn sign_in(
    state: &State<'_, AppState>,
    credential: &Credential,
    endpoints: &[Endpoint],
    privacy_accepted: Option<bool>,
) -> Result<CommunityAuth, SignInError> {
    let (status, body) = send_on_chain(endpoints, false, true, |endpoint| {
        let mut payload = json!({
            "studentNo": &credential.student_no,
            "campusCredential": &credential.profile_token,
        });
        if let Some(accepted) = privacy_accepted {
            payload["privacyAccepted"] = Value::Bool(accepted);
        }
        Ok(client(endpoint)?
            .post(endpoint.url("api/auth/login"))
            .json(&payload))
    })
    .await
    .map_err(SignInError::Failed)?;
    match sign_in_step(status.as_u16()) {
        SignInStep::SignedIn => {
            let token = access_token(&body)
                .ok_or_else(|| SignInError::Failed("社区登录没有返回 accessToken".into()))?;
            let (student_no, nickname) = account_fields(&body, &credential.student_no);
            store(state, credential, token)
                .await
                .map_err(SignInError::Failed)?;
            Ok(CommunityAuth::signed_in(student_no, nickname))
        }
        SignInStep::Unregistered => Ok(CommunityAuth::unregistered(credential.student_no.clone())),
        SignInStep::PrivacyConsent => Ok(CommunityAuth::privacy_required(
            credential.student_no.clone(),
        )),
        SignInStep::Expired => Err(SignInError::Expired),
        SignInStep::Conflict => Err(SignInError::Failed(
            "学号与校方信息不一致，请重新登录校园账号".into(),
        )),
        SignInStep::Unexpected(code) => {
            Err(SignInError::Failed(format!("社区登录失败（HTTP {code}）")))
        }
    }
}

/// Current community login state. A stored token is verified with `/api/me`;
/// a transient network failure keeps the local login instead of signing out.
#[tauri::command]
pub(crate) async fn community_auth_status(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<CommunityAuth, String> {
    crate::main_only(&window)?;
    let endpoints = endpoint_chain(&app, &state).await;
    let Ok(snapshot) = state.login().snapshot().await else {
        return Ok(CommunityAuth::signed_out(false));
    };
    let Some(token) = snapshot
        .account
        .sites
        .get(SERVICE)
        .and_then(|site| site.token.as_deref())
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .map(str::to_string)
    else {
        return Ok(pending_status(snapshot.account.student_id.clone(), &endpoints).await);
    };
    match me(&token, &endpoints).await {
        Ok(Some((student_no, nickname))) => Ok(CommunityAuth::signed_in(student_no, nickname)),
        Ok(None) => {
            clear(&state, &snapshot.account.id, snapshot.generation).await;
            Ok(pending_status(snapshot.account.student_id.clone(), &endpoints).await)
        }
        Err(_) => Ok(CommunityAuth {
            logged_in: true,
            student_no: snapshot.account.student_id.clone(),
            nickname: None,
            needs_register: false,
            has_account: true,
            needs_privacy_consent: false,
            seeded: false,
        }),
    }
}

/// Signs in with the active campus identity. New students get
/// `needsRegister` instead of an error, so the page can ask for a nickname.
/// A prebuilt account that has not accepted the terms gets
/// `needsPrivacyConsent`; the page retries with `privacy_accepted: true`.
#[tauri::command]
pub(crate) async fn community_login(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    privacy_accepted: Option<bool>,
) -> Result<CommunityAuth, String> {
    crate::main_only(&window)?;
    let _flight = state.login().flight(SERVICE).await;
    let endpoints = endpoint_chain(&app, &state).await;
    let mut creds = credential(&app, &state).await?;
    match sign_in(&state, &creds, &endpoints, privacy_accepted).await {
        Ok(result) => Ok(result),
        Err(SignInError::Expired) => {
            // ApiHub can reject a token that still looks unexpired (revoked or
            // issued for another service); renew once and retry.
            renew_profile(&app, &state).await?;
            creds = credential(&app, &state).await?;
            sign_in(&state, &creds, &endpoints, privacy_accepted)
                .await
                .map_err(sign_in_message)
        }
        Err(SignInError::Failed(message)) => Err(message),
    }
}

/// Registers the account on ApiHub, then signs in with the same credential.
async fn register_once(
    state: &State<'_, AppState>,
    credential: &Credential,
    nickname: &Option<String>,
    endpoints: &[Endpoint],
) -> Result<CommunityAuth, SignInError> {
    let mut payload = json!({
        "studentNo": &credential.student_no,
        "campusCredential": &credential.profile_token,
        "privacyAccepted": true,
    });
    if let Some(value) = nickname {
        payload["nickname"] = Value::String(value.clone());
    }
    let (status, _) = send_on_chain(endpoints, false, false, |endpoint| {
        Ok(client(endpoint)?
            .post(endpoint.url("api/auth/register"))
            .json(&payload))
    })
    .await
    .map_err(SignInError::Failed)?;
    match status.as_u16() {
        // 409 means the account already exists; signing in is still correct.
        200 | 201 | 409 => {}
        400 => return Err(SignInError::Failed("昵称或注册信息不符合要求".into())),
        401 => return Err(SignInError::Expired),
        code => return Err(SignInError::Failed(format!("社区注册失败（HTTP {code}）"))),
    }
    sign_in(state, credential, endpoints, Some(true)).await
}

/// Registers the account on ApiHub, then signs in with the same credential.
/// Registration needs an explicit privacy consent from the page.
#[tauri::command]
pub(crate) async fn community_register(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    nickname: Option<String>,
    privacy_accepted: bool,
) -> Result<CommunityAuth, String> {
    crate::main_only(&window)?;
    if !privacy_accepted {
        return Err("请先同意用校园身份创建社区账号".into());
    }
    let nickname = nickname
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());
    if let Some(value) = &nickname {
        if value.chars().count() > MAX_NICKNAME_CHARS {
            return Err(format!("昵称不能超过 {MAX_NICKNAME_CHARS} 个字符"));
        }
        if value.chars().any(char::is_control) {
            return Err("昵称包含不支持的字符".into());
        }
    }
    let _flight = state.login().flight(SERVICE).await;
    let endpoints = endpoint_chain(&app, &state).await;
    let mut creds = credential(&app, &state).await?;
    match register_once(&state, &creds, &nickname, &endpoints).await {
        Ok(result) => Ok(result),
        Err(SignInError::Expired) => {
            renew_profile(&app, &state).await?;
            creds = credential(&app, &state).await?;
            register_once(&state, &creds, &nickname, &endpoints)
                .await
                .map_err(sign_in_message)
        }
        Err(SignInError::Failed(message)) => Err(message),
    }
}

/// Drops the local community token; the campus login is untouched.
#[tauri::command]
pub(crate) async fn community_logout(
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<(), String> {
    crate::main_only(&window)?;
    let Ok(snapshot) = state.login().snapshot().await else {
        return Ok(());
    };
    state
        .login()
        .patch_account(&snapshot.account.id, Some(snapshot.generation), |account| {
            account.sites.remove(SERVICE);
            Ok(())
        })
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn saved_profile_token(account: &crate::accounts::Account) -> Option<String> {
        account
            .sites
            .get("profile")
            .and_then(|site| site.token.as_deref())
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .map(str::to_string)
    }

    #[test]
    fn the_token_is_read_only_from_the_response_envelope() {
        assert_eq!(
            access_token(&json!({"code": 200, "data": {"accessToken": "a.b.c"}})).as_deref(),
            Some("a.b.c")
        );
        assert!(access_token(&json!({"code": 200, "data": {"accessToken": "  "}})).is_none());
        assert!(access_token(&json!({"code": 200, "data": null})).is_none());
        assert!(access_token(&json!({"accessToken": "a.b.c"})).is_none());
    }

    #[test]
    fn account_fields_fall_back_to_the_requested_student_number() {
        let (student_no, nickname) = account_fields(
            &json!({"code": 200, "data": {"studentNo": " 0123 ", "nickname": " 梧桐 "}}),
            "9999",
        );
        assert_eq!(student_no, "0123");
        assert_eq!(nickname.as_deref(), Some("梧桐"));
        let (student_no, nickname) = account_fields(&json!({"code": 200, "data": null}), "9999");
        assert_eq!(student_no, "9999");
        assert!(nickname.is_none());
    }

    #[test]
    fn signed_out_states_remember_whether_a_campus_account_exists() {
        assert!(!CommunityAuth::signed_out(false).has_account);
        assert!(CommunityAuth::signed_out(true).has_account);
        let pending = CommunityAuth::unregistered("0123".into());
        assert!(pending.needs_register);
        assert!(pending.has_account);
        assert!(!pending.logged_in);
        let signed_out = CommunityAuth::pending(Some("0123".into()), Some("梧桐".into()), true);
        assert!(!signed_out.logged_in);
        assert!(!signed_out.needs_register);
        assert!(signed_out.seeded);
        assert_eq!(signed_out.student_no.as_deref(), Some("0123"));
        assert_eq!(signed_out.nickname.as_deref(), Some("梧桐"));
    }

    #[test]
    fn a_428_asks_for_privacy_consent_instead_of_failing() {
        assert_eq!(sign_in_step(428), SignInStep::PrivacyConsent);
        assert_eq!(sign_in_step(200), SignInStep::SignedIn);
        assert_eq!(sign_in_step(404), SignInStep::Unregistered);
        assert_eq!(sign_in_step(401), SignInStep::Expired);
        assert_eq!(sign_in_step(409), SignInStep::Conflict);
        assert_eq!(sign_in_step(500), SignInStep::Unexpected(500));

        let auth = CommunityAuth::privacy_required("0123".into());
        assert!(auth.needs_privacy_consent);
        assert!(auth.seeded);
        assert!(auth.has_account);
        assert!(!auth.logged_in);
        assert!(!auth.needs_register);
        assert_eq!(auth.student_no.as_deref(), Some("0123"));
    }

    #[test]
    fn lookup_reads_the_seeded_flag_from_the_envelope() {
        assert!(lookup_seeded(
            &json!({"code": 200, "data": {"seeded": true, "nickname": "梧桐"}})
        ));
        assert!(!lookup_seeded(
            &json!({"code": 200, "data": {"seeded": false}})
        ));
        assert!(!lookup_seeded(&json!({"code": 200, "data": null})));
        assert!(!lookup_seeded(&json!({"seeded": true})));
    }

    #[test]
    fn only_json_objects_and_arrays_count_as_a_hit() {
        assert_eq!(
            trusted_json(r#"{"message":"维护中"}"#.as_bytes()),
            Some(json!({"message": "维护中"}))
        );
        assert_eq!(trusted_json(br#"[{"id":1}]"#), Some(json!([{"id": 1}])));
        // An expired WebVPN session answers with its login page at HTTP 200.
        assert!(trusted_json(b"<!doctype html><html>login</html>").is_none());
        assert!(trusted_json(b"").is_none());
        assert!(trusted_json(b"null").is_none());
        assert!(trusted_json(br#""ok""#).is_none());
        assert!(trusted_json(b"not json").is_none());
    }

    /// Live probe: signs in to ApiHub with the saved account's profile token.
    /// It prints the HTTP result and nickname, never the token or student data.
    #[tokio::test]
    #[ignore = "live probe; reads the local account file and prints no credentials"]
    async fn live_community_login_probe() {
        let home = std::env::var("HOME").expect("home");
        let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
        crate::vault::initialize(directory.clone()).expect("credential store");
        let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
        let account = book.active().expect("active account");
        let Some(student_no) = account
            .student_id
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        else {
            println!("no student id");
            return;
        };
        let mut profile = saved_profile_token(account);
        println!(
            "saved_token_expired={}",
            profile
                .as_deref()
                .is_some_and(crate::commands::session::jwt_expired)
        );
        if profile
            .as_deref()
            .is_none_or(crate::commands::session::jwt_expired)
        {
            let Some(password) = account.password.as_ref() else {
                println!("no saved password; cannot renew");
                return;
            };
            match crate::auth::hello_login(&account.username, &password.0, "live-community-probe")
                .await
            {
                Ok((_cookies, fresh, _system)) => {
                    println!(
                        "renewed_token_expired={}",
                        crate::commands::session::jwt_expired(&fresh)
                    );
                    profile = Some(fresh);
                }
                Err(error) => {
                    println!("renew error: {error}");
                    return;
                }
            }
        }
        let Some(profile_token) = profile else {
            println!("no profile token; open 学籍档案 first");
            return;
        };
        let endpoints = [Endpoint::cloud()];
        match lookup(student_no, &endpoints).await {
            Ok(lookup) => println!(
                "lookup registered={} seeded={}",
                lookup.registered, lookup.seeded
            ),
            Err(error) => println!("lookup error: {error}"),
        }
        let (status, body) = send_on_chain(&endpoints, false, true, |endpoint| {
            Ok(client(endpoint)?
                .post(endpoint.url("api/auth/login"))
                .json(&json!({
                    "studentNo": student_no,
                    "campusCredential": profile_token,
                })))
        })
        .await
        .expect("request");
        let (returned_student_no, nickname) = account_fields(&body, student_no);
        println!(
            "login status={} token_len={} student_match={} nickname_present={}",
            status.as_u16(),
            access_token(&body)
                .map(|token| token.len().to_string())
                .unwrap_or_else(|| "none".into()),
            returned_student_no == student_no.trim(),
            nickname.is_some()
        );
    }
}
