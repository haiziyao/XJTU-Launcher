//! 加餐券 adapter. The voucher site keeps its own OAuth session: a campus CAS
//! session opens the OAuth entry, the callback lands on
//! `/page/cas/receiveCas.html`, and `/sso/login` returns the bearer token in
//! the `Authorization` response header (or a JWT in the body). The token is
//! stored under `sites.coupon` and never written to logs.
//!
//! Only the list and detail reads are implemented. Activating a voucher is a
//! write and is intentionally left out of this adapter.
use crate::{
    accounts::{Account, SiteSession},
    identity::auth,
    network::{limited_bytes, Transport},
};
use reqwest::{header::AUTHORIZATION, redirect::Policy, Client as Http};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::OnceLock, time::Duration};
use url::Url;

const BASE: &str = "https://egc.xjtu.edu.cn";
const SSO: &str = "https://egc.xjtu.edu.cn/sso/login";
const RECEIVE: &str = "https://egc.xjtu.edu.cn/page/cas/receiveCas.html";
const LIST: &str = "https://egc.xjtu.edu.cn/app/voucher/query.page.list";
const DETAIL: &str = "https://egc.xjtu.edu.cn/app/voucher/query.details";
/// OAuth entry (client_id 1596) used by both the cookie login and a
/// password-based renewal through `auth::service_login_landing`.
pub(crate) const LOGIN_URL: &str = "https://login.xjtu.edu.cn/cas/oauth2.0/authorize?response_type=code&client_id=1596&redirect_uri=https%3A%2F%2Forg.xjtu.edu.cn%2Fopenplatform%2Foauth%2Fauthorizesw%3Fredirect_uri%3Dbase64aHR0cHM6Ly9lZ2MueGp0dS5lZHUuY24vcGFnZS9jYXMvcmVjZWl2ZUNhcy5odG1sP3ZlcnNpb249U0FGVF9WRVJTSU9O&state=1995";
pub(crate) const LOGIN_REQUIRED: &str = "请先完成加餐券系统登录";
pub(crate) const LOGIN_EXPIRED: &str = "加餐券登录已失效，请重新登录";
/// `typeId: 4` is the voucher type used by the 加餐券 page.
const TYPE_ID: i64 = 4;
const PAGE_SIZE: u32 = 50;
const MAX_PAGES: u32 = 20;
const MAX_CARD_ID: usize = 128;
const MAX_RESPONSE: usize = 4 * 1024 * 1024;

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join("、"),
        _ => String::new(),
    }
}

fn text_any(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| {
            let value = text(value.get(*key));
            (!value.is_empty()).then_some(value)
        })
        .unwrap_or_default()
}

fn bool_any(value: &Value, keys: &[&str]) -> bool {
    keys.iter()
        .find_map(|key| match value.get(*key) {
            Some(Value::Bool(flag)) => Some(*flag),
            Some(Value::Number(number)) => Some(number.as_i64().is_some_and(|value| value != 0)),
            Some(Value::String(text)) => Some(matches!(
                text.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            )),
            _ => None,
        })
        .unwrap_or(false)
}

fn number_any(value: &Value, pointers: &[&str]) -> Option<u64> {
    pointers.iter().find_map(|pointer| {
        let value = value.pointer(pointer)?;
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
    })
}

fn plain_text(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let (breaks, tags) = {
        static RE: OnceLock<(regex::Regex, regex::Regex)> = OnceLock::new();
        RE.get_or_init(|| {
            (
                regex::Regex::new(r"(?i)<(br|/p|/div|/li|/tr|/h[1-6])\b[^>]*>").unwrap(),
                regex::Regex::new(r"(?s)<[^>]*>").unwrap(),
            )
        })
    };
    let text = breaks.replace_all(html, "\n");
    let text = tags.replace_all(&text, "");
    let text = text
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

pub(crate) fn validate_card_id(value: &str) -> Result<(), String> {
    let value = value.trim();
    if value.is_empty()
        || value.chars().count() > MAX_CARD_ID
        || value.chars().any(|character| character.is_control())
    {
        return Err("加餐券编号无效".into());
    }
    Ok(())
}

fn list_body(page: u32) -> Value {
    json!({
        "pageNum": page,
        "pageSize": PAGE_SIZE,
        "obj": {
            "typeId": TYPE_ID,
            // The site's "可使用" filter: status=1, count=1, expired=3.
            "status": "1",
            "count": "1",
            "expired": "3",
        },
        "json": true,
    })
}

fn rows_of(value: &Value) -> Option<&[Value]> {
    let mut nodes = vec![value];
    if let Some(data) = value.get("data") {
        nodes.push(data);
    }
    for node in nodes {
        if let Some(list) = node.as_array() {
            return Some(list);
        }
        for key in ["records", "list", "rows", "dataList"] {
            if let Some(list) = node.get(key).and_then(Value::as_array) {
                return Some(list);
            }
        }
    }
    None
}

fn total_of(value: &Value) -> Option<u64> {
    number_any(
        value,
        &[
            "/data/total",
            "/data/totalCount",
            "/data/totalNum",
            "/data/count",
            "/total",
            "/totalCount",
            "/count",
        ],
    )
}

fn status_text(item: &Value) -> String {
    let explicit = text_any(
        item,
        &[
            "statusText",
            "statusName",
            "stateName",
            "statusDesc",
            "useStatusName",
        ],
    );
    if !explicit.is_empty() {
        return explicit;
    }
    if bool_any(item, &["expired", "isExpired", "overdue"]) {
        return "已过期".into();
    }
    // Do not invent labels for numeric statuses the reference client has not
    // confirmed; show the raw value instead.
    text_any(item, &["status", "state", "useStatus", "statusCode"])
}

fn coupon_row(item: &Value) -> Option<Value> {
    let card_id = text_any(item, &["cardId", "card_id", "id", "voucherId", "couponId"]);
    let title = text_any(
        item,
        &[
            "name",
            "title",
            "voucherName",
            "couponName",
            "goodsName",
            "typeName",
        ],
    );
    if card_id.is_empty() && title.is_empty() {
        return None;
    }
    Some(json!({
        "cardId": card_id,
        "id": text_any(item, &["id", "voucherId", "couponId"]),
        "title": title,
        "typeName": text_any(item, &["typeName", "type"]),
        "amount": text_any(item, &["amount", "value", "denomination", "faceValue", "money", "price"]),
        "balance": text_any(item, &["balance", "remain", "remaining"]),
        "status": text_any(item, &["status", "state", "useStatus", "statusCode"]),
        "statusText": status_text(item),
        "expired": bool_any(item, &["expired", "isExpired", "expire", "overdue"]),
        "startTime": text_any(item, &["startTime", "start_time", "validStart", "beginTime", "effectiveTime"]),
        "endTime": text_any(item, &["endTime", "end_time", "validEnd", "expireTime", "expiryTime", "deadline"]),
        "usedAt": text_any(item, &["useTime", "usedAt", "use_time", "consumeTime"]),
        "merchant": text_any(item, &["merchant", "store", "shopName", "useStore", "usePlace"]),
        "description": plain_text(&text_any(item, &["description", "desc", "remark", "rule", "notice", "useRule"])),
        "code": text_any(item, &["code", "cardNo", "voucherCode", "couponCode"]),
    }))
}

fn parse_page(value: &Value) -> Result<(Vec<Value>, Option<u64>, bool), String> {
    let list = rows_of(value).ok_or("加餐券列表格式已变化")?;
    let total = total_of(value);
    let rows = list
        .iter()
        .filter_map(coupon_row)
        // The page opens the detail by `cardId`; a row without one is not
        // selectable, so it is not returned as a list entry.
        .filter(|row| {
            row["cardId"]
                .as_str()
                .is_some_and(|card_id| !card_id.is_empty())
        })
        .collect::<Vec<_>>();
    let has_more = list.len() >= PAGE_SIZE as usize;
    Ok((rows, total, has_more))
}

pub struct Client {
    transport: Transport,
    token: String,
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        let site = account.sites.get("coupon").ok_or(LOGIN_REQUIRED)?;
        Self::from_session(site)
    }

    fn from_session(session: &SiteSession) -> Result<Self, String> {
        let token = session
            .token
            .as_deref()
            .filter(|token| !token.is_empty())
            .ok_or(LOGIN_REQUIRED)?;
        Ok(Self {
            transport: Transport::new(session.cookies.as_deref())?,
            token: token.to_string(),
        })
    }

    async fn post(&self, url: &str, body: &Value) -> Result<Value, String> {
        let response = self
            .transport
            .client
            .post(url)
            .header(AUTHORIZATION, self.token.as_str())
            .header("Referer", RECEIVE)
            .header("Accept", "application/json, text/plain, */*")
            .header("Content-Type", "application/json;charset=UTF-8")
            .json(body)
            .send()
            .await
            .map_err(|_| "无法连接加餐券系统，请检查网络后重试")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(LOGIN_EXPIRED.into());
        }
        if !status.is_success() {
            return Err(format!("加餐券服务暂不可用（HTTP {}）", status.as_u16()));
        }
        let bytes = limited_bytes(response, MAX_RESPONSE).await?;
        if std::env::var_os("XJTU_DEBUG_COUPON").is_some() {
            eprintln!(
                "coupon post {} -> {}: {}",
                url,
                status.as_u16(),
                String::from_utf8_lossy(&bytes)
                    .chars()
                    .take(300)
                    .collect::<String>()
            );
        }
        if String::from_utf8_lossy(&bytes)
            .trim_start()
            .starts_with('<')
        {
            return Err(LOGIN_EXPIRED.into());
        }
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "加餐券返回了非预期数据，登录可能已失效".to_string())?;
        if value.get("success").and_then(Value::as_bool) == Some(false) {
            let message = text(value.get("message").or_else(|| value.get("msg")));
            if message.contains("登录") || message.contains("令牌") || message.contains("token")
            {
                return Err(LOGIN_EXPIRED.into());
            }
            return Err(if message.is_empty() {
                "加餐券请求被拒绝".into()
            } else {
                format!("加餐券请求被拒绝：{message}")
            });
        }
        if let Some(code) = value.get("code") {
            let code = code
                .as_i64()
                .or_else(|| code.as_str().and_then(|text| text.trim().parse().ok()));
            if matches!(code, Some(401) | Some(403)) {
                return Err(LOGIN_EXPIRED.into());
            }
            if !matches!(code, None | Some(0) | Some(200)) {
                let message = text(value.get("message").or_else(|| value.get("msg")));
                return Err(if message.is_empty() {
                    format!("加餐券请求被拒绝（code {})", code.unwrap_or_default())
                } else {
                    format!("加餐券请求被拒绝：{message}")
                });
            }
        }
        Ok(value)
    }

    async fn page(&self, page: u32) -> Result<(Vec<Value>, Option<u64>, bool), String> {
        let value = self.post(LIST, &list_body(page)).await?;
        parse_page(&value)
    }

    /// Read every page of vouchers. `list(account)` has no page argument, so
    /// pages are merged here; a repeated card id appears only once.
    pub async fn list(&self) -> Result<Value, String> {
        let mut rows = Vec::new();
        let mut seen = HashSet::new();
        let mut total = None;
        let mut more = false;
        for page in 1..=MAX_PAGES {
            let before = rows.len();
            let (page_rows, page_total, has_more) = self.page(page).await?;
            total = total.or(page_total);
            for row in page_rows {
                let card_id = row["cardId"].as_str().unwrap_or_default();
                let key = if card_id.is_empty() {
                    format!(
                        "{}|{}",
                        row["code"].as_str().unwrap_or_default(),
                        row["title"].as_str().unwrap_or_default()
                    )
                } else {
                    format!("id:{card_id}")
                };
                if seen.insert(key) {
                    rows.push(row);
                }
            }
            // An endpoint that ignores `pageNum` would otherwise be requested
            // MAX_PAGES times with the same answer.
            more = has_more
                && rows.len() > before
                && total.is_none_or(|total| (rows.len() as u64) < total);
            if !more {
                break;
            }
        }
        Ok(json!({
            "rows": rows,
            "total": total,
            "hasMore": more,
        }))
    }

    pub async fn detail(&self, card_id: &str) -> Result<Value, String> {
        validate_card_id(card_id)?;
        let card_id = card_id.trim();
        let value = self
            .post(DETAIL, &json!({"cardId": card_id, "json": true}))
            .await?;
        let data = match value.get("data") {
            Some(data) if data.is_object() => data,
            _ if value.is_object() => &value,
            _ => return Err("加餐券详情格式已变化".into()),
        };
        let mut mapped = coupon_row(data).unwrap_or_else(|| json!({}));
        let object = mapped.as_object_mut().ok_or("加餐券详情格式已变化")?;
        object.insert("cardId".into(), json!(card_id));
        if object
            .get("title")
            .and_then(Value::as_str)
            .is_none_or(|title| title.is_empty())
        {
            object.insert(
                "title".into(),
                json!(text_any(
                    data,
                    &["name", "title", "voucherName", "couponName", "goodsName"]
                )),
            );
        }
        Ok(mapped)
    }
}

/// List the account's vouchers with the saved `sites.coupon` session. The
/// command layer renews that session through `login` when it is missing or
/// expired.
pub async fn list(account: &Account) -> Result<Value, String> {
    Client::connect(account)?.list().await
}

/// One voucher's detail. `card_id` comes from `list`.
pub async fn detail(account: &Account, card_id: &str) -> Result<Value, String> {
    validate_card_id(card_id)?;
    Client::connect(account)?.detail(card_id).await
}

fn login_host(url: &Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && url
            .host_str()
            .is_some_and(|host| host == "xjtu.edu.cn" || host.ends_with(".xjtu.edu.cn"))
}

fn valid_token(value: &str) -> bool {
    let value = value.trim();
    !value.is_empty() && value.len() <= 16 * 1024 && !value.chars().any(char::is_control)
}

fn looks_like_jwt(value: &str) -> bool {
    let parts = value.split('.').collect::<Vec<_>>();
    parts.len() == 3
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.len() <= 8 * 1024)
}

fn token_from_json(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return valid_token(text).then(|| text.to_string());
    }
    let object = value.as_object()?;
    for key in [
        "token",
        "accessToken",
        "access_token",
        "Authorization",
        "authorization",
        "jwt",
        "idToken",
    ] {
        if let Some(text) = object.get(key).and_then(Value::as_str) {
            if valid_token(text) {
                return Some(text.to_string());
            }
        }
    }
    if let Some(data) = object.get("data") {
        if let Some(token) = token_from_json(data) {
            return Some(token);
        }
    }
    object
        .values()
        .filter_map(Value::as_str)
        .find(|text| looks_like_jwt(text))
        .map(str::to_string)
}

fn token_from_bytes(bytes: &[u8]) -> Option<String> {
    if let Ok(value) = serde_json::from_slice::<Value>(bytes) {
        if let Some(token) = token_from_json(&value) {
            return Some(token);
        }
    }
    let text = String::from_utf8_lossy(bytes);
    let text = text.trim();
    (looks_like_jwt(text) && valid_token(text)).then(|| text.to_string())
}

#[allow(dead_code)]
fn code_from_url(url: &Url) -> Option<String> {
    let find = |query: &str| {
        url::form_urlencoded::parse(query.as_bytes())
            .find(|(key, _)| matches!(key.as_ref(), "code" | "ticket" | "authCode" | "auth_code"))
            .map(|(_, value)| value.into_owned())
            .filter(|value| !value.is_empty() && value.len() <= 512)
    };
    find(url.query().unwrap_or_default()).or_else(|| {
        url.fragment()
            .and_then(|fragment| fragment.split_once('?'))
            .and_then(|(_, query)| find(query))
    })
}

#[allow(dead_code)]
fn code_from_text(text: &str) -> Option<String> {
    let re = regex::Regex::new(
        r#"(?i)(?:code|ticket|authCode|auth_code)["']?\s*[:=]\s*["']?([A-Za-z0-9._\-]{4,512})"#,
    )
    .ok()?;
    re.captures(text).map(|captures| captures[1].to_string())
}

fn token_from_reply(
    status: reqwest::StatusCode,
    header: Option<String>,
    bytes: &[u8],
) -> Option<String> {
    if !status.is_success() && !status.is_redirection() {
        return None;
    }
    header
        .filter(|token| valid_token(token))
        .or_else(|| token_from_bytes(bytes))
}

pub(crate) async fn login(account: &Account, visitor: &str) -> Result<SiteSession, String> {
    let mut last_error = None;
    for saved in [
        account.direct_cookies.as_deref(),
        Some(account.cookies.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        match login_with(saved).await {
            Ok(session) => return Ok(session),
            Err(error) => last_error = Some(error),
        }
    }
    let password = account.password.as_ref().ok_or_else(|| {
        last_error
            .clone()
            .unwrap_or_else(|| "需要重新登录校园账号".into())
    })?;
    let (transport, page) =
        auth::direct_login_landing(LOGIN_URL, &account.username, &password.0, visitor).await?;
    // Fetching the receive page establishes the egc session cookie the SSO
    // exchange and the voucher API rely on.
    if page.url.host_str() == Some("egc.xjtu.edu.cn") {
        if let Ok(receive) = Http::builder()
            .user_agent(crate::network::USER_AGENT)
            .use_native_tls()
            .cookie_provider(transport.cookies.clone())
            .redirect(Policy::none())
            .timeout(Duration::from_secs(25))
            .build()
        {
            let _ = receive.get(page.url.clone()).send().await;
        }
    }
    let callback = callback_params(&page.url, &page.html).ok_or_else(|| {
        format!(
            "加餐券登录没有返回授权码（停留在 {}）",
            page.url.host_str().unwrap_or("未知页面")
        )
    })?;
    let post = Http::builder()
        .user_agent(crate::network::USER_AGENT)
        .use_native_tls()
        .cookie_provider(transport.cookies.clone())
        .redirect(Policy::none())
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "无法创建加餐券登录连接")?;
    let token = exchange(&post, &callback).await?;
    let client = Client { transport, token };
    client.list().await?;
    Ok(SiteSession {
        cookies: Some(client.transport.snapshot()?),
        token: Some(client.token),
        system_type: None,
    })
}

struct Callback {
    code: String,
    user_type: String,
    employee_no: String,
}

fn find_param(text: &str, key: &str) -> Option<String> {
    let pattern = format!(r#"[?&#]{key}=([^&#"']*)"#);
    let encoded = regex::Regex::new(&pattern)
        .ok()?
        .captures(text)?
        .get(1)?
        .as_str()
        .to_string();
    let decoded = url::form_urlencoded::parse(format!("v={encoded}").as_bytes())
        .next()
        .map(|(_, value)| value.into_owned())
        .unwrap_or(encoded);
    (!decoded.trim().is_empty()).then_some(decoded)
}

fn callback_params(url: &Url, html: &str) -> Option<Callback> {
    let text = format!(
        "{url}
{html}"
    );
    let code = find_param(&text, "code")?;
    Some(Callback {
        code,
        user_type: find_param(&text, "userType").unwrap_or_default(),
        employee_no: find_param(&text, "employeeNo").unwrap_or_default(),
    })
}

async fn login_with(saved: &str) -> Result<SiteSession, String> {
    let transport = Transport::new(Some(saved))?;
    let http = Http::builder()
        .user_agent(crate::network::USER_AGENT)
        .use_native_tls()
        .cookie_provider(transport.cookies.clone())
        .redirect(Policy::custom(|attempt| {
            if login_host(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "无法创建加餐券连接")?;
    let post = Http::builder()
        .user_agent(crate::network::USER_AGENT)
        .use_native_tls()
        .cookie_provider(transport.cookies.clone())
        .redirect(Policy::none())
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "无法创建加餐券登录连接")?;
    let entry = Url::parse(LOGIN_URL).map_err(|_| "加餐券登录地址无效")?;
    let response = http
        .get(entry)
        .send()
        .await
        .map_err(|_| "无法连接加餐券登录服务，请检查网络后重试")?;
    let host = response.url().host_str().unwrap_or("未知页面").to_string();
    if host == "login.xjtu.edu.cn" || host == "org.xjtu.edu.cn" {
        return Err("加餐券需要重新登录校园账号".into());
    }
    let url = response.url().clone();
    let bytes = limited_bytes(response, 2 * 1024 * 1024).await?;
    let body = String::from_utf8_lossy(&bytes).into_owned();
    let callback = callback_params(&url, &body)
        .ok_or_else(|| format!("加餐券登录没有返回授权码（停留在 {host}）"))?;
    let token = exchange(&post, &callback).await?;
    let client = Client { transport, token };
    client.list().await?;
    Ok(SiteSession {
        cookies: Some(client.transport.snapshot()?),
        token: Some(client.token),
        system_type: None,
    })
}

async fn exchange(http: &Http, callback: &Callback) -> Result<String, String> {
    let mut url = Url::parse(SSO).map_err(|_| "加餐券登录地址无效")?;
    url.query_pairs_mut()
        .append_pair("code", &callback.code)
        .append_pair("userType", &callback.user_type)
        .append_pair("employeeNo", &callback.employee_no);
    let response = http
        .post(url)
        .header("Referer", RECEIVE)
        .header("Origin", BASE)
        .header("Accept", "application/json, text/javascript, */*; q=0.01")
        .header("Content-Type", "application/json;charset=UTF-8")
        .header("X-Requested-With", "XMLHttpRequest")
        .json(&json!({"json": true}))
        .send()
        .await
        .map_err(|_| "加餐券登录请求失败，请检查网络")?;
    let status = response.status();
    let header = response
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .map(str::to_string);
    let bytes = limited_bytes(response, 2 * 1024 * 1024).await?;
    token_from_reply(status, header, &bytes)
        .ok_or_else(|| format!("加餐券登录被拒绝（HTTP {}）", status.as_u16()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_rows_are_mapped_and_deduped() {
        let value = json!({
            "code": 200,
            "data": {
                "records": [
                    {
                        "cardId": "c1",
                        "name": "食堂加餐券",
                        "amount": 15,
                        "status": 1,
                        "statusText": "未使用",
                        "expired": false,
                        "endTime": "2026-12-31",
                        "merchant": "兴庆食堂"
                    },
                    {
                        "cardId": "c1",
                        "name": "食堂加餐券（重复）",
                        "amount": 15
                    },
                    {"name": "没有编号"}
                ],
                "total": "2"
            }
        });
        let (rows, total, has_more) = parse_page(&value).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["cardId"], "c1");
        assert_eq!(rows[0]["title"], "食堂加餐券");
        assert_eq!(rows[0]["amount"], "15");
        assert_eq!(rows[0]["merchant"], "兴庆食堂");
        assert_eq!(total, Some(2));
        assert!(!has_more);
    }

    #[test]
    fn list_answers_may_wrap_the_rows() {
        let item = json!({"cardId": "c", "name": "券"});
        for answer in [
            json!([item]),
            json!({"data": [item]}),
            json!({"data": {"list": [item]}}),
            json!({"data": {"rows": [item]}}),
            json!({"records": [item]}),
        ] {
            assert_eq!(parse_page(&answer).unwrap().0.len(), 1);
        }
        assert!(parse_page(&json!({"message": "ok"})).is_err());
    }

    #[test]
    fn status_labels_are_only_derived_from_confirmed_fields() {
        assert_eq!(status_text(&json!({"statusText": "已使用"})), "已使用");
        assert_eq!(status_text(&json!({"expired": true})), "已过期");
        assert_eq!(status_text(&json!({"status": 9})), "9");
        assert_eq!(status_text(&json!({})), "");
    }

    #[test]
    fn card_ids_and_list_body_are_bounded() {
        assert!(validate_card_id("card-1").is_ok());
        assert!(validate_card_id("").is_err());
        assert!(validate_card_id(&"x".repeat(MAX_CARD_ID + 1)).is_err());
        let body = list_body(2);
        assert_eq!(body["pageNum"], 2);
        assert_eq!(body["obj"]["typeId"], 4);
        assert_eq!(body["json"], true);
    }

    #[test]
    fn tokens_and_authorization_codes_are_recognised() {
        assert_eq!(
            code_from_url(
                &Url::parse("https://egc.xjtu.edu.cn/page/cas/receiveCas.html?code=abc.def")
                    .unwrap()
            )
            .as_deref(),
            Some("abc.def")
        );
        assert_eq!(
            code_from_text(r#"window.location="receiveCas.html?code=xyz123""#).as_deref(),
            Some("xyz123")
        );
        assert_eq!(
            token_from_json(&json!({"data": {"accessToken": "a.b.c"}})).as_deref(),
            Some("a.b.c")
        );
        assert!(token_from_json(&json!({"token": ""})).is_none());
    }

    #[test]
    fn only_https_xjtu_hosts_are_followed() {
        for good in [
            "https://egc.xjtu.edu.cn/page/cas/receiveCas.html",
            "https://org.xjtu.edu.cn/openplatform/oauth/authorizesw",
            "https://login.xjtu.edu.cn/cas/login",
        ] {
            assert!(login_host(&Url::parse(good).unwrap()), "{good}");
        }
        for bad in [
            "http://egc.xjtu.edu.cn/",
            "https://egc.xjtu.edu.cn.evil.test/",
            "https://u:p@egc.xjtu.edu.cn/",
            "https://example.com/",
        ] {
            assert!(!login_host(&Url::parse(bad).unwrap()), "{bad}");
        }
    }
}
