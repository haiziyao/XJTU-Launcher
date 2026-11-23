//! 请假 (student leave) adapter.
//!
//! The service lives on the same host as attendance: `bk-kq` for
//! undergraduates and `yjs-kq` for postgraduates, under the `/sa` business
//! gateway. It reuses the attendance business token (`account.token`) and the
//! account cookie jar, and every request must carry `X-Business-Token` plus
//! `X-System: WEB`. A business code of `0` means success and `4001` means the
//! session expired.
//!
//! Request bodies and row fields follow the reference client but have not been
//! checked against a live account. Parsing therefore reads several likely key
//! names and leaves unknown values `null` instead of inventing them; the
//! command layer and the page must be verified with a real account before the
//! page is called accepted.
//!
//! Writes follow the project rule: [`Client::apply`], [`Client::withdraw`] and
//! [`Client::cancel`] only preview when `confirm` is false; the school is
//! called only with `confirm = true`, and a write is never retried here.
use crate::{
    accounts::Account,
    network::{limited_bytes, AccessMode, Transport},
};
use reqwest::{RequestBuilder, Response};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::time::Duration;
use url::Url;

/// Returned when the service answers `4001` (or an expired HTTP session) on a
/// read. The command layer may renew the saved account once and retry a read.
pub(crate) const LOGIN_EXPIRED: &str = "请假服务登录已失效，请重新登录校园账号";

const PAGE_SIZE: u32 = 20;
const MAX_EVIDENCE: usize = 20 * 1024 * 1024;
const MAX_REASON: usize = 2_000;
const MAX_SHORT: usize = 128;
const MAX_EVIDENCE_FILES: usize = 9;

/// Where the service starts its CAS login for the account's degree. Wiring a
/// session renewal should pass this to `auth::direct_login`.
#[allow(dead_code)]
pub(crate) fn login_url(degree: &str) -> Result<&'static str, String> {
    match degree {
        "undergraduate" => Ok("https://bk-kq.xjtu.edu.cn/sa/auth/cas/login/pc"),
        "postgraduate" => Ok("https://yjs-kq.xjtu.edu.cn/sa/auth/cas/login/pc"),
        _ => Err("不支持的校园身份".into()),
    }
}

fn host(degree: &str) -> Result<&'static str, String> {
    match degree {
        "undergraduate" => Ok("bk-kq.xjtu.edu.cn"),
        "postgraduate" => Ok("yjs-kq.xjtu.edu.cn"),
        _ => Err("不支持的校园身份".into()),
    }
}

/// One leave application as the user typed it. Field names are camelCase on
/// the wire (`leaveType`, `startTime`, …).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Apply {
    pub leave_type: String,
    pub start_time: String,
    pub end_time: String,
    pub reason: String,
    /// 去向. The school may call this `destination`, `address` or `place`; only
    /// `destination` is sent today.
    #[serde(default)]
    pub destination: Option<String>,
    /// 联系电话. The school may call this `phone` or `contactPhone`.
    #[serde(default)]
    pub contact_phone: Option<String>,
    /// Identifiers returned by [`Client::upload_evidence`]. The request key the
    /// school expects (`evidenceIds` here) is not confirmed.
    #[serde(default)]
    pub evidence: Vec<String>,
}

impl Apply {
    pub fn validate(&self) -> Result<(), String> {
        if leave_kind(&self.leave_type).is_none() {
            return Err("请选择病假或事假".into());
        }
        if !valid_moment(self.start_time.trim()) || !valid_moment(self.end_time.trim()) {
            return Err("请选择有效的请假起止时间".into());
        }
        // The page sends `YYYY-MM-DDTHH:mm`; accept a space separator as well
        // and compare in one form so the two inputs cannot disagree on order.
        if self.start_time.trim().replace(' ', "T") >= self.end_time.trim().replace(' ', "T") {
            return Err("结束时间必须晚于开始时间".into());
        }
        let reason = self.reason.trim();
        if reason.is_empty() || reason.chars().count() > MAX_REASON {
            return Err(format!("请填写不超过 {MAX_REASON} 字的事由"));
        }
        for value in [&self.destination, &self.contact_phone]
            .into_iter()
            .flatten()
        {
            if value.trim().len() > MAX_SHORT {
                return Err("去向或联系电话过长".into());
            }
        }
        if self.evidence.len() > MAX_EVIDENCE_FILES {
            return Err(format!("最多附带 {MAX_EVIDENCE_FILES} 个附件"));
        }
        if let Some(bad) = self.evidence.iter().find(|id| !valid_id(id)) {
            return Err(format!("附件标识无效：{bad}"));
        }
        Ok(())
    }

    fn body(&self) -> Value {
        let mut body = Map::new();
        body.insert("leaveType".into(), json!(leave_kind(&self.leave_type)));
        body.insert("startTime".into(), json!(self.start_time.trim()));
        body.insert("endTime".into(), json!(self.end_time.trim()));
        body.insert("reason".into(), json!(self.reason.trim()));
        if let Some(value) = self.destination.as_deref().map(str::trim) {
            if !value.is_empty() {
                body.insert("destination".into(), json!(value));
            }
        }
        if let Some(value) = self.contact_phone.as_deref().map(str::trim) {
            if !value.is_empty() {
                body.insert("contactPhone".into(), json!(value));
            }
        }
        if !self.evidence.is_empty() {
            body.insert("evidenceIds".into(), json!(self.evidence));
        }
        Value::Object(body)
    }
}

pub struct Client {
    transport: Transport,
    token: String,
    mode: AccessMode,
    base: String,
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        if account.token.trim().is_empty() {
            return Err(LOGIN_EXPIRED.into());
        }
        Ok(Self {
            transport: Transport::with_timeout(Some(&account.cookies), Duration::from_secs(20))?,
            token: account.token.clone(),
            mode: account.mode,
            base: format!("https://{}/sa", host(&account.degree)?),
        })
    }

    fn target(&self, path: &str) -> Result<Url, String> {
        let logical =
            Url::parse(&format!("{}{path}", self.base)).map_err(|_| "请假接口地址无效")?;
        Transport::address(&logical, self.mode)
    }

    fn signed(&self, request: RequestBuilder) -> RequestBuilder {
        request
            .header("X-Business-Token", &self.token)
            .header("X-System", "WEB")
            .header("Accept", "application/json")
            .header("Referer", format!("{}/", self.base))
    }

    async fn send(
        &self,
        request: RequestBuilder,
        write: Option<&'static str>,
    ) -> Result<Value, String> {
        let response = self.signed(request).send().await.map_err(|_| match write {
            Some(label) => {
                format!("{label}结果未知：网络中断。请先到请假系统核对，确认前不要重试。")
            }
            None => "无法连接请假服务，请检查网络或重新登录".to_string(),
        })?;
        self.decode(response, write).await
    }

    async fn decode(
        &self,
        response: Response,
        write: Option<&'static str>,
    ) -> Result<Value, String> {
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(match write {
                Some(label) => format!("请假服务登录已失效，本次{label}未完成，请重新登录校园账号"),
                None => LOGIN_EXPIRED.into(),
            });
        }
        if !status.is_success() {
            return Err(match write {
                Some(label) => {
                    format!(
                        "请假服务拒绝请求（HTTP {}），本次{label}未完成",
                        status.as_u16()
                    )
                }
                None => format!("请假服务暂不可用（HTTP {}）", status.as_u16()),
            });
        }
        let bytes = limited_bytes(response, 2 * 1024 * 1024)
            .await
            .map_err(|_| match write {
                Some(label) => format!("{label}结果未知：响应读取失败，请先到请假系统核对。"),
                None => "请假服务返回的数据不完整".to_string(),
            })?;
        let value: Value = serde_json::from_slice(&bytes).map_err(|_| match write {
            Some(label) => {
                format!("{label}结果未知：请假服务返回了无法识别的内容，请先到请假系统核对。")
            }
            None => "请假服务返回了非预期数据".to_string(),
        })?;
        match code(&value) {
            Some(0) => Ok(value.get("data").cloned().unwrap_or(Value::Null)),
            Some(4001) => Err(match write {
                Some(label) => format!("请假服务登录已失效，本次{label}未完成，请重新登录校园账号"),
                None => LOGIN_EXPIRED.into(),
            }),
            Some(other) => {
                let message = message(&value);
                Err(if message.is_empty() {
                    format!("请假服务未接受请求（code {other}）")
                } else {
                    message
                })
            }
            None => {
                if value.get("success").and_then(Value::as_bool) == Some(false) {
                    let message = message(&value);
                    return Err(if message.is_empty() {
                        "请假服务未接受请求".into()
                    } else {
                        message
                    });
                }
                Ok(value.get("data").cloned().unwrap_or(value))
            }
        }
    }

    async fn read(&self, path: &str, query: &[(&str, &str)]) -> Result<Value, String> {
        let mut target =
            Url::parse(&format!("{}{path}", self.base)).map_err(|_| "请假接口地址无效")?;
        if !query.is_empty() {
            target.query_pairs_mut().extend_pairs(query);
        }
        let target = Transport::address(&target, self.mode)?;
        self.send(self.transport.client.get(target), None).await
    }

    /// The current semester's leave window. Returned as the school sent it;
    /// the field names are not confirmed yet.
    pub async fn semester_window(&self) -> Result<Value, String> {
        self.read("/student/leaves/semester-window", &[]).await
    }

    /// The approval flow and form rules for one leave type (`SICK` or
    /// `PERSONAL`). Returned as the school sent it.
    pub async fn flow_preview(&self, leave_type: &str) -> Result<Value, String> {
        let kind = leave_kind(leave_type).ok_or("请选择病假或事假")?;
        self.read("/student/leaves/flow-preview", &[("leaveType", kind)])
            .await
    }

    /// Applications of the current account, newest first as the school sorts
    /// them. `status` is passed through untouched because its codes differ
    /// between deployments.
    pub async fn list(&self, page: u32, status: Option<&str>) -> Result<Value, String> {
        if !(1..=200).contains(&page) {
            return Err("请选择有效的页码".into());
        }
        let mut body = Map::new();
        body.insert("pageNum".into(), json!(page));
        body.insert("pageSize".into(), json!(PAGE_SIZE));
        if let Some(status) = status.map(str::trim).filter(|status| !status.is_empty()) {
            if status.len() > 32 {
                return Err("请假状态筛选无效".into());
            }
            body.insert("data".into(), json!({ "status": status }));
        }
        let data = self
            .send(
                self.transport
                    .client
                    .post(self.target("/student/leaves/page")?)
                    .json(&Value::Object(body)),
                None,
            )
            .await?;
        Ok(list_value(&data, page))
    }

    /// Submit one leave application. `confirm = false` validates the input and
    /// fetches the flow preview without writing anything.
    pub async fn apply(&self, request: &Apply, confirm: bool) -> Result<Value, String> {
        request.validate()?;
        if !confirm {
            let flow = self.flow_preview(&request.leave_type).await?;
            return Ok(json!({
                "preview": true,
                "confirmRequired": true,
                "action": "apply",
                "request": request.body(),
                "flow": flow,
                "message": "预览阶段没有提交。请向用户复述请假类型、起止时间、事由和附件；用户明确确认后再带 confirm=true 调用。"
            }));
        }
        let data = self
            .send(
                self.transport
                    .client
                    .post(self.target("/student/leaves")?)
                    .json(&request.body()),
                Some("请假申请提交"),
            )
            .await?;
        Ok(json!({
            "submitted": true,
            "id": scalar(&data, &["id", "leaveId"]),
            "result": data,
        }))
    }

    /// Withdraw an application. Preview first unless the caller confirmed.
    pub async fn withdraw(&self, id: &str, confirm: bool) -> Result<Value, String> {
        self.change(id, "withdraw", confirm).await
    }

    /// Cancel an application. Preview first unless the caller confirmed.
    pub async fn cancel(&self, id: &str, confirm: bool) -> Result<Value, String> {
        self.change(id, "cancel", confirm).await
    }

    async fn change(&self, id: &str, action: &'static str, confirm: bool) -> Result<Value, String> {
        if !valid_id(id) {
            return Err("请假申请编号无效".into());
        }
        let (label, note) = match action {
            "withdraw" => ("撤回", "确认后才会撤回这条请假申请"),
            _ => ("取消", "确认后才会取消这条请假申请，结果以学校状态为准"),
        };
        if !confirm {
            return Ok(json!({
                "preview": true,
                "confirmRequired": true,
                "action": action,
                "id": id,
                "message": note,
            }));
        }
        let data = self
            .send(
                self.transport
                    .client
                    .post(self.target(&format!("/student/leaves/{id}/{action}"))?)
                    .json(&json!({})),
                Some(label),
            )
            .await?;
        Ok(json!({ "done": true, "action": action, "id": id, "result": data }))
    }

    /// Upload one evidence file and return the school's answer. The multipart
    /// field name (`file`) is not confirmed yet.
    pub async fn upload_evidence(
        &self,
        name: &str,
        bytes: Vec<u8>,
        mime: &str,
    ) -> Result<Value, String> {
        let name = evidence_name(name)?;
        if bytes.is_empty() || bytes.len() > MAX_EVIDENCE {
            return Err("附件需大于 0 且不超过 20 MB".into());
        }
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(name)
            .mime_str(mime)
            .map_err(|_| "附件类型不受支持")?;
        let form = reqwest::multipart::Form::new().part("file", part);
        self.send(
            self.transport
                .client
                .post(self.target("/student/leaves/evidence/upload")?)
                .multipart(form),
            Some("附件上传"),
        )
        .await
    }
}

fn leave_kind(value: &str) -> Option<&'static str> {
    match value.trim().to_ascii_uppercase().as_str() {
        "SICK" => Some("SICK"),
        "PERSONAL" => Some("PERSONAL"),
        _ => None,
    }
}

fn valid_moment(value: &str) -> bool {
    value.len() >= 10
        && value.len() <= 32
        && value.get(..10).is_some_and(super::queries::valid_date)
}

fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

fn evidence_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    let clean = name
        .rsplit(&['/', '\\'][..])
        .next()
        .unwrap_or_default()
        .trim();
    if clean.is_empty() || clean.len() > 180 {
        return Err("附件文件名无效".into());
    }
    Ok(clean.to_string())
}

fn code(value: &Value) -> Option<i64> {
    value.get("code").and_then(|code| {
        code.as_i64()
            .or_else(|| code.as_str().and_then(|text| text.trim().parse().ok()))
    })
}

fn message(value: &Value) -> String {
    let text = ["message", "msg"]
        .iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .or_else(|| {
            ["message", "msg"]
                .iter()
                .find_map(|key| value.get("data")?.get(*key)?.as_str())
        })
        .unwrap_or_default()
        .trim();
    text.chars().take(200).collect()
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
            return Value::String(value.chars().take(16 * 1024).collect());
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

fn total(data: &Value) -> u64 {
    ["total", "totalCount", "count", "totalNum"]
        .iter()
        .find_map(|key| data.get(*key))
        .and_then(|value| {
            value
                .as_u64()
                .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        })
        .unwrap_or(0)
}

fn rows(data: &Value) -> Option<Vec<Value>> {
    if let Some(rows) = data.as_array() {
        return Some(rows.clone());
    }
    for key in ["rows", "list", "records", "items", "data"] {
        if let Some(rows) = data.get(key).and_then(Value::as_array) {
            return Some(rows.clone());
        }
    }
    None
}

/// Normalise one application row. Candidate keys come from the reference
/// client; every missing value stays `null`.
fn row(value: &Value) -> Value {
    json!({
        "id": scalar(value, &["id", "leaveId"]),
        "type": pick(value, &["leaveType", "type"]),
        "typeName": pick(value, &["leaveTypeName", "typeName"]),
        "status": scalar(value, &["status", "flowStatus", "state"]),
        "statusName": pick(value, &["statusName", "statusText", "stateName"]),
        "start": pick(value, &["startTime", "startDate", "beginTime", "beginDate"]),
        "end": pick(value, &["endTime", "endDate", "finishTime"]),
        "days": scalar(value, &["days", "leaveDays", "duration"]),
        "reason": pick(value, &["reason", "leaveReason", "description"]),
        "currentNode": pick(value, &["currentNodeName", "currentNode", "nodeName"]),
        "created": pick(value, &["createTime", "createdAt", "applyTime"]),
        "canWithdraw": flag(value, &["canWithdraw", "withdrawAble", "allowWithdraw"]),
        "canCancel": flag(value, &["canCancel", "cancelAble", "allowCancel"]),
    })
}

fn list_value(data: &Value, page: u32) -> Value {
    let list = rows(data);
    let mapped = list
        .as_ref()
        .map(|list| list.iter().map(row).collect::<Vec<_>>())
        .unwrap_or_default();
    let total = total(data);
    let total = if total == 0 && !mapped.is_empty() {
        mapped.len() as u64
    } else {
        total
    };
    let mut value = json!({
        "page": page,
        "total": total,
        "rows": mapped,
    });
    if list.is_none() {
        // The envelope was not recognised. Keep the raw answer so the page can
        // say so, instead of pretending there are no applications.
        if let Some(object) = value.as_object_mut() {
            object.insert("unparsed".into(), data.clone());
        }
    }
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply() -> Apply {
        Apply {
            leave_type: "sick".into(),
            start_time: "2026-11-20 08:00".into(),
            end_time: "2026-11-21 18:00".into(),
            reason: "发热就医".into(),
            destination: Some(" 校医院 ".into()),
            contact_phone: Some(String::new()),
            evidence: vec!["ev-1".into()],
        }
    }

    #[test]
    fn validates_leave_input_and_normalises_the_body() {
        let request = apply();
        assert!(request.validate().is_ok());
        assert_eq!(
            request.body(),
            json!({
                "leaveType": "SICK",
                "startTime": "2026-11-20 08:00",
                "endTime": "2026-11-21 18:00",
                "reason": "发热就医",
                "destination": "校医院",
                "evidenceIds": ["ev-1"],
            })
        );
        for (start, end) in [
            ("2026-11-21", "2026-11-20"),
            ("2026-13-01", "2026-13-02"),
            ("", "2026-11-20"),
        ] {
            let mut bad = apply();
            bad.start_time = start.into();
            bad.end_time = end.into();
            assert!(bad.validate().is_err(), "{start} → {end}");
        }
        let mut bad = apply();
        bad.reason = "   ".into();
        assert!(bad.validate().is_err());
        bad.reason = "事由".into();
        bad.leave_type = "OTHER".into();
        assert!(bad.validate().is_err());
        bad.leave_type = "personal".into();
        bad.evidence = vec!["../etc".into()];
        assert!(bad.validate().is_err());
    }

    #[test]
    fn maps_code_envelopes_and_messages() {
        assert_eq!(code(&json!({"code": 0})), Some(0));
        assert_eq!(code(&json!({"code": "4001"})), Some(4001));
        assert_eq!(code(&json!({})), None);
        assert_eq!(
            message(&json!({"data": {"message": " 不在请假时间范围 "}})),
            "不在请假时间范围"
        );
        assert_eq!(
            message(&json!({"msg": "x".repeat(300)})).chars().count(),
            200
        );
    }

    #[test]
    fn normalises_leave_rows_and_keeps_unknown_values_null() {
        let data = json!({
            "total": "2",
            "list": [
                {"leaveId": 7, "leaveType": "SICK", "leaveTypeName": "病假",
                 "status": 1, "statusName": "审批中", "startTime": "2026-11-20 08:00",
                 "endTime": "2026-11-21 18:00", "reason": "就医",
                 "canWithdraw": "true", "canCancel": 0},
                {"id": "8", "type": "PERSONAL"}
            ]
        });
        let value = list_value(&data, 1);
        assert_eq!(value["total"], 2);
        assert_eq!(value["rows"][0]["id"], 7);
        assert_eq!(value["rows"][0]["typeName"], "病假");
        assert_eq!(value["rows"][0]["canWithdraw"], true);
        assert_eq!(value["rows"][0]["canCancel"], false);
        assert_eq!(value["rows"][1]["status"], Value::Null);
        assert!(value.get("unparsed").is_none());
    }

    #[test]
    fn unrecognised_envelopes_are_reported_not_emptied() {
        let value = list_value(&json!({"code": 0, "data": {"somethingNew": []}}), 2);
        assert_eq!(value["page"], 2);
        assert_eq!(value["rows"].as_array().unwrap().len(), 0);
        assert!(value["unparsed"].is_object());
    }

    #[test]
    fn ids_and_evidence_names_are_bounded() {
        assert!(valid_id("12"));
        assert!(valid_id("a-b_c"));
        let long = "1".repeat(65);
        for bad in ["", "../1", "1/2", long.as_str()] {
            assert!(!valid_id(bad), "{bad}");
        }
        assert_eq!(evidence_name("/tmp/诊断证明.pdf").unwrap(), "诊断证明.pdf");
        assert_eq!(evidence_name(r"C:\Users\a\证明.jpg").unwrap(), "证明.jpg");
        assert!(evidence_name("   ").is_err());
    }

    #[test]
    fn login_urls_follow_the_degree() {
        assert!(login_url("undergraduate").unwrap().contains("bk-kq"));
        assert!(login_url("postgraduate").unwrap().contains("yjs-kq"));
        assert!(login_url("other").is_err());
    }
}
