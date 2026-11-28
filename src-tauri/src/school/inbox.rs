//! 门户待办 / 消息 adapter.
//!
//! Both services sit behind 一网通办 and require the `x-id-token` header:
//!
//! | module    | endpoint                                                        |
//! | --------- | --------------------------------------------------------------- |
//! | 待办      | `transaction.xjtu.edu.cn/ttc/api/ttc/center-list/getToDoList`   |
//! | 消息      | `message-service.xjtu.edu.cn/center/api/v1/instantMessage/getAppMessageList/new` |
//!
//! The token is the `idToken` inside the one-time CAS ticket JWT that 一网通办
//! returns on its landing URL. The login flow in `identity/auth.rs` already
//! parses that ticket for the profile lookup, but it does not keep the token
//! today. This module reads it from `account.sites["portal"].token` (with
//! `"ywtb"` accepted as a fallback) and fails with [`TOKEN_REQUIRED`] when the
//! account has none. It never fabricates rows and never guesses whether the
//! missing token means "empty".
//!
//! The response envelopes and row field names have not been verified with a
//! live account, so rows are normalised from several likely keys and an
//! unrecognised envelope is returned under `unparsed` instead of being shown
//! as an empty list.
use crate::{
    accounts::Account,
    network::{limited_bytes, trusted},
};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use reqwest::Client as Http;
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

pub(crate) const TOKEN_REQUIRED: &str =
    "门户待办与消息需要一网通办令牌；当前账号没有保存该令牌，请重新登录校园账号后再试";
pub(crate) const IDLE: &str = "门户登录态已失效，请重新登录校园账号";

const TODOS: &str = "https://transaction.xjtu.edu.cn/ttc/api/ttc/center-list/getToDoList";
const MESSAGES: &str =
    "https://message-service.xjtu.edu.cn/center/api/v1/instantMessage/getAppMessageList/new";
const DEFAULT_PAGE_SIZE: u32 = 30;
const MAX_TEXT: usize = 16 * 1024;

/// The `idToken` from a 一网通办 CAS landing URL (`?ticket=<jwt>`). Wiring the
/// login flow should store the result as `account.sites["portal"].token`.
pub(crate) fn token_from_ticket(url: &Url) -> Option<String> {
    let (_, ticket) = url.query_pairs().find(|(key, _)| key == "ticket")?;
    id_token(&ticket)
}

/// Decodes the ticket JWT payload and keeps only `idToken`.
fn id_token(ticket: &str) -> Option<String> {
    if ticket.is_empty() || ticket.len() > 16 * 1024 {
        return None;
    }
    let payload = ticket.split('.').nth(1)?;
    let bytes = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).ok()?;
    if bytes.len() > MAX_TEXT {
        return None;
    }
    let value: Value = serde_json::from_slice(&bytes).ok()?;
    let token = value.get("idToken")?.as_str()?;
    (token.len() <= MAX_TEXT && token_shape(token)).then(|| token.to_string())
}

/// A JWT-shaped value made of base64url characters and dots.
fn token_shape(token: &str) -> bool {
    !token.is_empty()
        && token
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
}

pub struct Client {
    http: Http,
    token: String,
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        let token = ["portal", "ywtb"]
            .iter()
            .find_map(|key| {
                account
                    .sites
                    .get(*key)
                    .and_then(|site| site.token.as_deref())
                    .map(str::trim)
                    .filter(|token| token_shape(token))
                    .map(str::to_string)
            })
            .ok_or(TOKEN_REQUIRED)?;
        Ok(Self {
            http: super::direct::account(account)?,
            token,
        })
    }

    /// Pending items from 办事大厅. `page` starts at 1.
    pub async fn todos(&self, page: u32) -> Result<Value, String> {
        self.list(TODOS, page.max(1), DEFAULT_PAGE_SIZE, todo_row)
            .await
    }

    /// Messages from the message centre. `page` starts at 0.
    pub async fn messages(&self, page: u32) -> Result<Value, String> {
        self.list(MESSAGES, page, DEFAULT_PAGE_SIZE, message_row)
            .await
    }

    /// Paged variants for callers that ask for a different size.
    #[allow(dead_code)]
    pub async fn todos_page(&self, page: u32, size: u32) -> Result<Value, String> {
        self.list(TODOS, page.max(1), size, todo_row).await
    }

    #[allow(dead_code)]
    pub async fn messages_page(&self, page: u32, size: u32) -> Result<Value, String> {
        self.list(MESSAGES, page, size, message_row).await
    }

    async fn list(
        &self,
        url: &str,
        page: u32,
        size: u32,
        map: fn(&Value) -> Value,
    ) -> Result<Value, String> {
        if page > 100 || !(1..=50).contains(&size) {
            return Err("请选择有效的页码".into());
        }
        let mut target = Url::parse(url).map_err(|_| "门户接口地址无效")?;
        if !trusted(&target) {
            return Err("门户接口地址不受支持".into());
        }
        target
            .query_pairs_mut()
            .append_pair("pageIndex", &page.to_string())
            .append_pair("pageSize", &size.to_string());
        let response = self
            .http
            .get(target)
            .header("x-id-token", &self.token)
            .header("x-device-info", "PC")
            .header("x-terminal-info", "PC")
            .header("Accept", "application/json")
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|_| "无法连接门户服务，请检查网络后重试")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(IDLE.into());
        }
        if !status.is_success() {
            return Err(format!("门户服务暂不可用（HTTP {}）", status.as_u16()));
        }
        let bytes = limited_bytes(response, 2 * 1024 * 1024).await?;
        // A login page is HTML: the saved token did not reach the service even
        // though the request itself succeeded.
        if bytes.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'<') {
            return Err(IDLE.into());
        }
        let value: Value =
            serde_json::from_slice(&bytes).map_err(|_| "门户返回了非预期数据".to_string())?;
        // The gateway answers errors as `{code, message, timestamp, took}` with
        // no data at all. Surface that message instead of "unknown structure".
        if find_rows(&value).is_none() {
            if let Some(error) = gateway_error(&value) {
                return Err(error);
            }
        }
        Ok(normalise(&value, page, size, map))
    }
}

/// `None` when the envelope has no gateway status or reports success.
fn gateway_error(value: &Value) -> Option<String> {
    let code = value.get("code").and_then(|code| {
        code.as_i64()
            .or_else(|| code.as_str().and_then(|text| text.trim().parse().ok()))
    })?;
    if matches!(code, 0 | 200) {
        return None;
    }
    let message = value
        .get("message")
        .or_else(|| value.get("msg"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    let auth = matches!(code, 401 | 403)
        || message.contains("登录")
        || message.to_lowercase().contains("token")
        || message.contains("认证");
    if auth {
        return Some(IDLE.into());
    }
    Some(if message.is_empty() {
        format!("门户服务返回错误（{code}）")
    } else {
        format!("门户服务返回：{message}")
    })
}

fn normalise(value: &Value, page: u32, size: u32, map: fn(&Value) -> Value) -> Value {
    let rows = find_rows(value);
    let total = find_total(value)
        .unwrap_or_else(|| rows.as_ref().map(|rows| rows.len() as u64).unwrap_or(0));
    let mapped = rows
        .as_ref()
        .map(|rows| rows.iter().map(map).collect::<Vec<_>>())
        .unwrap_or_default();
    let mut result = json!({
        "pageIndex": page,
        "pageSize": size,
        "total": total,
        "rows": mapped,
    });
    if rows.is_none() {
        // Keep the school's answer so the page can say the format is unknown
        // rather than showing an empty inbox.
        if let Some(object) = result.as_object_mut() {
            object.insert("unparsed".into(), value.clone());
        }
    }
    result
}

fn find_rows(value: &Value) -> Option<Vec<Value>> {
    if let Some(rows) = value.as_array() {
        return Some(rows.clone());
    }
    const KEYS: &[&str] = &[
        "rows",
        "list",
        "records",
        "items",
        "dataList",
        "messageList",
        "todoList",
        "data",
    ];
    for key in KEYS {
        if let Some(rows) = value.get(*key).and_then(Value::as_array) {
            return Some(rows.clone());
        }
    }
    let data = value.get("data")?;
    if let Some(rows) = data.as_array() {
        return Some(rows.clone());
    }
    for key in KEYS {
        if let Some(rows) = data.get(*key).and_then(Value::as_array) {
            return Some(rows.clone());
        }
    }
    None
}

fn find_total(value: &Value) -> Option<u64> {
    const KEYS: &[&str] = &["total", "totalCount", "count", "totalNum"];
    let pick = |object: &Value| {
        KEYS.iter()
            .find_map(|key| object.get(*key))
            .and_then(number)
    };
    pick(value).or_else(|| value.get("data").and_then(pick))
}

fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
        .or_else(|| {
            value
                .as_f64()
                .filter(|number| *number >= 0.0 && number.fract() == 0.0)
                .map(|number| number as u64)
        })
}

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(value)) => value.to_string(),
        _ => String::new(),
    }
}

fn pick(row: &Value, keys: &[&str]) -> Value {
    for key in keys {
        let value = text(row.get(*key));
        if !value.is_empty() {
            return Value::String(value.chars().take(MAX_TEXT).collect());
        }
    }
    Value::Null
}

fn scalar(row: &Value, keys: &[&str]) -> Value {
    for key in keys {
        match row.get(*key) {
            Some(value @ Value::Number(_)) => return value.clone(),
            Some(Value::String(text)) if !text.trim().is_empty() => {
                return Value::String(text.trim().to_string())
            }
            _ => {}
        }
    }
    Value::Null
}

fn flag(row: &Value, keys: &[&str]) -> Value {
    for key in keys {
        match row.get(*key) {
            Some(Value::Bool(value)) => return json!(value),
            Some(Value::Number(value)) => {
                if let Some(number) = value.as_i64() {
                    return json!(number != 0);
                }
            }
            Some(Value::String(value)) if !value.is_empty() => {
                return json!(matches!(
                    value.trim().to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "read" | "done"
                ))
            }
            _ => {}
        }
    }
    Value::Null
}

fn message_row(row: &Value) -> Value {
    json!({
        "id": scalar(row, &["id", "messageId", "msgId", "instantMessageId"]),
        "title": pick(row, &["title", "messageTitle", "msgTitle", "subject"]),
        "summary": pick(row, &["content", "messageContent", "summary", "description", "digest"]),
        "source": pick(row, &["appName", "sourceName", "systemName", "sender", "sendUser"]),
        "time": pick(row, &["createTime", "sendTime", "publishTime", "time", "createdAt"]),
        "read": flag(row, &["isRead", "read", "readFlag"]),
        "url": pick(row, &["url", "link", "detailUrl", "pcUrl", "mobileUrl"]),
    })
}

fn todo_row(row: &Value) -> Value {
    json!({
        "id": scalar(row, &["id", "todoId", "taskId", "businessId"]),
        "title": pick(row, &["title", "todoTitle", "taskTitle", "name", "subject"]),
        "summary": pick(row, &["content", "description", "summary", "remark"]),
        "source": pick(row, &["appName", "sourceName", "systemName", "serviceName"]),
        "time": pick(row, &["createTime", "sendTime", "startTime", "time", "createdAt"]),
        "due": pick(row, &["dueTime", "endTime", "deadline", "expireTime"]),
        "status": scalar(row, &["status", "state", "handleStatus"]),
        "statusName": pick(row, &["statusName", "statusText", "stateName"]),
        "url": pick(row, &["url", "link", "detailUrl", "pcUrl", "mobileUrl"]),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn make_ticket(payload: Value) -> String {
        let body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap());
        format!("header.{body}.signature")
    }

    #[test]
    fn extracts_the_id_token_from_the_cas_ticket() {
        let ticket = make_ticket(json!({"idToken": "a.b-c_d"}));
        let url = Url::parse(&format!("https://ywtb.xjtu.edu.cn/?path=x&ticket={ticket}")).unwrap();
        assert_eq!(token_from_ticket(&url).as_deref(), Some("a.b-c_d"));
        let clean = Url::parse("https://ywtb.xjtu.edu.cn/?path=x").unwrap();
        assert!(token_from_ticket(&clean).is_none());
        let no_token = make_ticket(json!({"sub": "student"}));
        let wrong = Url::parse(&format!("https://ywtb.xjtu.edu.cn/?ticket={no_token}")).unwrap();
        assert!(token_from_ticket(&wrong).is_none());
        assert!(id_token("header.not-base64.sig").is_none());
    }

    #[test]
    fn normalises_message_envelopes() {
        let value = normalise(
            &json!({
                "code": 0,
                "data": {
                    "total": 1,
                    "list": [{
                        "messageId": 42,
                        "messageTitle": "选课通知",
                        "content": "明天开始选课",
                        "createTime": "2026-11-20 09:00",
                        "isRead": 0,
                        "pcUrl": "https://ywtb.xjtu.edu.cn/x"
                    }]
                }
            }),
            0,
            30,
            message_row,
        );
        assert_eq!(value["total"], 1);
        assert_eq!(value["rows"][0]["id"], 42);
        assert_eq!(value["rows"][0]["title"], "选课通知");
        assert_eq!(value["rows"][0]["read"], false);
        assert!(value.get("unparsed").is_none());
    }

    #[test]
    fn normalises_todo_envelopes_and_reports_unknown_shapes() {
        let value = normalise(
            &json!({
                "data": {
                    "records": [{
                        "todoId": "t-1",
                        "todoTitle": "困难补助申请",
                        "appName": "学生事务",
                        "status": 1,
                        "statusName": "待办理",
                        "dueTime": "2026-11-30"
                    }]
                }
            }),
            1,
            30,
            todo_row,
        );
        assert_eq!(value["rows"][0]["id"], "t-1");
        assert_eq!(value["rows"][0]["source"], "学生事务");
        assert_eq!(value["rows"][0]["status"], 1);
        let unknown = normalise(&json!({"result": {"weird": []}}), 1, 30, todo_row);
        assert_eq!(unknown["rows"].as_array().unwrap().len(), 0);
        assert!(unknown["unparsed"].is_object());
    }

    /// A gateway error envelope carries no rows; its message must reach the
    /// page, and an auth code must read as an expired portal login.
    #[test]
    fn gateway_errors_are_surfaced_instead_of_unparsed() {
        let auth = json!({"code": 401, "message": "未登录", "timestamp": 1, "took": 2});
        assert_eq!(gateway_error(&auth).as_deref(), Some(IDLE));
        let other = json!({"code": 1001, "message": "参数错误"});
        assert_eq!(
            gateway_error(&other).as_deref(),
            Some("门户服务返回：参数错误")
        );
        let bare = json!({"code": 500});
        assert_eq!(
            gateway_error(&bare).as_deref(),
            Some("门户服务返回错误（500）")
        );
        assert!(gateway_error(&json!({"code": 200, "data": {}})).is_none());
        assert!(gateway_error(&json!({"data": []})).is_none());
    }

    #[test]
    fn keeps_direct_arrays_and_numeric_strings() {
        let value = normalise(&json!([{ "title": "hello" }]), 0, 10, message_row);
        assert_eq!(value["total"], 1);
        assert_eq!(value["rows"][0]["title"], "hello");
        assert_eq!(number(&json!("12")), Some(12));
        assert_eq!(number(&json!(12.0)), Some(12));
        assert_eq!(number(&json!(1.5)), None);
    }
}
