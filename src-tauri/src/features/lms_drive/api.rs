//! Personal file endpoints, including writes not covered by Login Core's read-only service.
//! Adapted from XJTU-Login-Core's api/lms.rs (MIT).
use crate::{
    network::{self, AccessMode, Transport},
    school::{lms, LMS_LOGIN},
};
use reqwest::{Method, RequestBuilder, Response};
use serde_json::{json, Value};
use std::time::Duration;
use url::Url;

pub(super) type Result<T> = std::result::Result<T, Error>;
const JSON_LIMIT: usize = 8 * 1024 * 1024;
const FILE_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug)]
pub(crate) enum Error {
    Expired,
    Network(String),
    Unexpected(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Expired => f.write_str("思源学堂会话已失效"),
            Self::Network(s) | Self::Unexpected(s) => f.write_str(s),
        }
    }
}

pub(crate) struct LmsApi {
    transport: Transport,
    mode: AccessMode,
    student_number: String,
    // A closure may perform many mutations (chunk upload or batch delete).
    // A later session error must never replay earlier mutations.
    wrote: std::sync::atomic::AtomicBool,
}

/// Require independent evidence of both an authenticated LMS identity and the
/// active student's number. A display name, alias or LMS id alone is insufficient.
fn verify_owner(profile: &Value, expected: &str) -> Result<()> {
    let valid_id = profile["id"].as_u64().is_some_and(|id| id > 0)
        || profile["id"]
            .as_str()
            .is_some_and(|s| !s.trim().is_empty() && s.trim() != "0");
    if !valid_id || profile.get("success").and_then(Value::as_bool) == Some(false) {
        return Err(Error::Expired);
    }
    let number = match &profile["user_no"] {
        Value::String(s) if !s.trim().is_empty() => s.trim().to_owned(),
        Value::Number(n) if n.as_u64().is_some_and(|n| n > 0) => n.to_string(),
        _ => {
            return Err(Error::Unexpected(
                "思源学堂未返回有效学号，已停止写入".into(),
            ))
        }
    };
    if expected.is_empty() || !expected.bytes().all(|c| c.is_ascii_digit()) || number != expected {
        return Err(Error::Unexpected(
            "无法确认思源学堂与当前账号的学号一致，已停止写入".into(),
        ));
    }
    Ok(())
}

impl LmsApi {
    pub(super) fn new(cookies: &str, account: &crate::accounts::Account) -> Result<Self> {
        let transport = Transport::new(Some(cookies)).map_err(|_| Error::Expired)?;
        Ok(Self {
            transport,
            mode: account.mode,
            student_number: account
                .student_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(account.username.trim())
                .to_owned(),
            wrote: false.into(),
        })
    }

    pub(super) fn can_renew(&self) -> bool {
        !self.wrote.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn request(&self, method: Method, path: &str) -> Result<RequestBuilder> {
        let url = Url::parse(&format!("{LMS_LOGIN}{path}"))
            .map_err(|_| Error::Unexpected("网盘路径无效".into()))?;
        let address = Transport::address(&url, self.mode).map_err(Error::Unexpected)?;
        Ok(self
            .transport
            .client
            .request(method, address)
            .header("Referer", format!("{LMS_LOGIN}/"))
            .header("X-Requested-With", "XMLHttpRequest"))
    }

    async fn send(&self, request: RequestBuilder) -> Result<Response> {
        request.send().await.map_err(|e| {
            Error::Network(
                if e.is_timeout() {
                    "思源学堂请求超时"
                } else {
                    "思源学堂连接失败"
                }
                .into(),
            )
        })
    }

    fn check(status: reqwest::StatusCode) -> Result<()> {
        match status.as_u16() {
            200..=299 => Ok(()),
            301..=303 | 307 | 308 | 401 => Err(Error::Expired),
            403 => Err(Error::Unexpected(
                "思源学堂拒绝了这次请求，当前账号可能没有权限".into(),
            )),
            code => Err(Error::Unexpected(format!(
                "思源学堂请求失败（HTTP {code}）"
            ))),
        }
    }

    async fn json(&self, req: RequestBuilder) -> Result<Value> {
        let resp = self.send(req).await?;
        let status = resp.status();
        if status.is_redirection() || status.as_u16() == 401 {
            return Err(Error::Expired);
        }
        let raw = network::limited_bytes(resp, JSON_LIMIT)
            .await
            .map_err(Error::Network)?;
        Self::decode(status, &raw)
    }

    fn decode(status: reqwest::StatusCode, raw: &[u8]) -> Result<Value> {
        let parsed = serde_json::from_slice::<Value>(raw).ok();
        if !status.is_success() {
            if let Some(message) = parsed.as_ref().and_then(network::server_reason) {
                return Err(Error::Unexpected(format!(
                    "思源学堂请求失败（HTTP {}）：{message}",
                    status.as_u16()
                )));
            }
            Self::check(status)?;
        }
        if raw.is_empty() {
            return Ok(Value::Null);
        }
        let value = parsed.ok_or_else(|| Error::Unexpected("思源学堂响应格式异常".into()))?;
        if lms::login_expired(&value) {
            return Err(Error::Expired);
        }
        if value.get("success").and_then(Value::as_bool) == Some(false) {
            return Err(Error::Unexpected(
                network::server_reason(&value).unwrap_or_else(|| "思源学堂未接受请求".into()),
            ));
        }
        Ok(value)
    }

    async fn get(&self, path: &str) -> Result<Value> {
        self.json(self.request(Method::GET, path)?).await
    }

    async fn mutate(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value> {
        let mut req = self.request(method, path)?;
        if let Some(body) = body {
            req = req.json(&body);
        }
        if self.can_renew() {
            // Verify the session before the first write, so renewal only retries reads.
            let profile = self.get("/api/profile").await?;
            verify_owner(&profile, &self.student_number)?;
            self.wrote.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.json(req).await
    }

    pub(super) async fn resources(
        &self,
        page: u32,
        page_size: u32,
        conditions: &Value,
    ) -> Result<Value> {
        let query = url::form_urlencoded::Serializer::new(String::new())
            .append_pair("page", &page.to_string())
            .append_pair("page_size", &page_size.to_string())
            .append_pair("conditions", &conditions.to_string())
            .finish();
        self.get(&format!("/api/user/resources?{query}")).await
    }

    pub(super) async fn upload_references(&self, id: u64) -> Result<Value> {
        self.get(&format!("/api/uploads/{id}/references")).await
    }

    pub(super) async fn create_folder(&self, parent_id: u64, name: &str) -> Result<Value> {
        self.mutate(
            Method::POST,
            "/api/uploads",
            Some(json!({"parent_id":parent_id,"name":name,"is_folder":true})),
        )
        .await
    }

    pub(super) async fn upload(
        &self,
        parent_id: u64,
        name: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<Value> {
        let body = json!({
            "name":name,"size":bytes.len(),"parent_type":null,"parent_id":parent_id,
            "is_scorm":false,"is_wmpkg":false,"source":"","is_marked_attachment":false,"embed_material_type":""
        });
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(name.to_owned())
            .mime_str(content_type)
            .map_err(|_| Error::Unexpected("无效的内容类型".into()))?;
        let info = self
            .mutate(Method::POST, "/api/uploads", Some(body))
            .await?;
        let id = info
            .get("id")
            .and_then(super::json_u64)
            .ok_or_else(|| Error::Unexpected("思源学堂未返回上传编号".into()))?;
        let url = lms::upload_url(info["upload_url"].as_str().unwrap_or_default(), id)
            .map_err(Error::Unexpected)?;
        let address = Transport::address(&url, self.mode).map_err(Error::Unexpected)?;
        self.json(
            self.transport
                .client
                .put(address)
                .timeout(FILE_TIMEOUT)
                .multipart(reqwest::multipart::Form::new().part("file", part)),
        )
        .await?;
        Ok(info)
    }

    pub(super) async fn rename(&self, id: u64, name: &str) -> Result<Value> {
        self.mutate(
            Method::PUT,
            &format!("/api/uploads/{id}"),
            Some(json!({"name":name})),
        )
        .await
    }

    pub(super) async fn delete_upload(&self, id: u64) -> Result<()> {
        self.mutate(Method::DELETE, &format!("/api/uploads/{id}"), None)
            .await
            .map(|_| ())
    }

    pub(super) async fn download(&self, id: u64) -> Result<Vec<u8>> {
        let req = self.request(Method::GET, &format!("/api/uploads/{id}/blob"))?;
        let mut resp = self.send(req.timeout(FILE_TIMEOUT)).await?;
        if resp.status().is_redirection() {
            let location = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| Error::Unexpected("附件地址缺失".into()))?;
            let url = lms::media_url(location, self.mode).map_err(|_| Error::Expired)?;
            resp = self
                .send(self.transport.client.get(url).timeout(FILE_TIMEOUT))
                .await?;
        }
        Self::check(resp.status())?;
        let bytes = network::limited_bytes(resp, super::MAX_UPLOAD as usize)
            .await
            .map_err(Error::Network)?;
        if bytes.len() <= JSON_LIMIT
            && serde_json::from_slice::<Value>(&bytes).is_ok_and(|v| lms::login_expired(&v))
        {
            return Err(Error::Expired);
        }
        Ok(bytes)
    }

    pub(super) async fn storage(&self) -> Result<Value> {
        let (used, assigned, available) = tokio::try_join!(
            self.get("/api/user/storage-used"),
            self.get("/api/user/storage-assigned"),
            self.get("/api/user/available-storage")
        )?;
        Ok(
            json!({"used":used["storage_used"],"assigned":assigned["storage_assigned"],"available":available["available_storage"]}),
        )
    }

    pub(super) async fn upload_limits(&self) -> Result<Value> {
        let (formats, sizes) = tokio::try_join!(
            self.get("/api/upload/supported-formats"),
            self.get("/api/upload/size-constraint")
        )?;
        Ok(json!({"formats":formats,"sizeLimits":sizes}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::StatusCode;

    #[test]
    fn write_preflight_requires_authenticated_profile_and_exact_student_number() {
        for invalid in [
            Value::Null,
            json!({}),
            json!({"id":0,"user_no":"001"}),
            json!({"id":1,"success":false,"user_no":"001"}),
            json!({"id":1}),
            json!({"id":1,"user_no":" "}),
            json!({"id":1,"user_no":"002"}),
            json!({"id":1,"user_no":1}),
        ] {
            assert!(verify_owner(&invalid, "001").is_err());
        }
        assert!(verify_owner(&json!({"id":123,"user_no":"001"}), "001").is_ok());
        assert!(verify_owner(&json!({"id":"123","user_no":42}), "42").is_ok());
        assert!(verify_owner(&json!({"id":123,"user_no":"alias"}), "alias").is_err());
    }

    #[test]
    fn drive_distinguishes_session_expiry_from_permission_denial_and_write_rejection() {
        let login = br#"{"success":false,"url":"/login"}"#;
        assert!(matches!(
            LmsApi::decode(StatusCode::OK, login),
            Err(Error::Expired)
        ));
        let rejected = br#"{"success":false,"message":"quota exceeded"}"#;
        for status in [StatusCode::FORBIDDEN, StatusCode::OK] {
            let err = LmsApi::decode(status, rejected).unwrap_err();
            assert!(matches!(err,Error::Unexpected(ref text) if text.contains("quota exceeded")));
        }
        assert_eq!(
            LmsApi::decode(StatusCode::NO_CONTENT, b"").unwrap(),
            Value::Null
        );
    }
}
