//! 思源学堂（LMS）。
//!
//! 旧版 `lms.xjtu.edu.cn` 是 REST 接口；新版 `lms-new.xjtu.edu.cn` 同源提供
//! `/api/user/resources` 等接口。两种都在这里收口，调用方不用关心主机。

use crate::constants;
use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct LmsApi<'a> {
    requester: Requester<'a>,
}

impl<'a> LmsApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    pub fn requester(&self) -> Requester<'a> {
        self.requester
    }

    /// 当前登录用户的基本信息。
    pub async fn profile(&self) -> Result<Value> {
        self.requester
            .value(&format!("{}{}", constants::LMS, constants::LMS_PROFILE))
            .await
    }

    /// 我的课程列表。
    pub async fn courses(&self) -> Result<Value> {
        self.requester
            .post_read(&format!("{}/api/my-courses", constants::LMS))
            .await
    }

    /// 个人资源库列表（新版）。
    ///
    /// `conditions` 直接透传给服务端，例如
    /// `{"fileType":"all","keyword":"","parentId":null,"sortPredicate":"created_at","reverse":true}`。
    pub async fn resources(&self, page: u32, page_size: u32, conditions: &Value) -> Result<Value> {
        let raw = conditions.to_string();
        let conditions = urlencoding::encode(&raw);
        self.requester
            .value(&format!(
                "{}/api/user/resources?page={page}&page_size={page_size}&conditions={conditions}",
                constants::LMS
            ))
            .await
    }

    /// 文件被哪些课程作业 / 公告引用（新版「关联处」）。
    pub async fn upload_references(&self, upload_id: u64) -> Result<Value> {
        self.requester
            .value(&format!(
                "{}/api/uploads/{upload_id}/references",
                constants::LMS
            ))
            .await
    }

    /// 新建文件夹。`parent_id` 为 0 表示根目录。
    pub async fn create_folder(&self, parent_id: u64, name: &str) -> Result<Value> {
        let body = serde_json::json!({
            "parent_id": parent_id,
            "name": name,
            "is_folder": true,
        });
        self.requester
            .send_json(reqwest::Method::POST, &format!("{}/api/uploads", constants::LMS), &body)
            .await
    }

    /// 上传文件：先建元数据，再以 multipart 把字节 PUT 到返回的 `upload_url`。
    ///
    /// `parent_id` 为 0 表示根目录；`name` 带扩展名。
    pub async fn upload(
        &self,
        parent_id: u64,
        name: &str,
        bytes: Vec<u8>,
        content_type: &str,
    ) -> Result<Value> {
        let body = serde_json::json!({
            "name": name,
            "size": bytes.len(),
            "parent_type": null,
            "parent_id": parent_id,
            "is_scorm": false,
            "is_wmpkg": false,
            "source": "",
            "is_marked_attachment": false,
            "embed_material_type": "",
        });
        let info: Value = self
            .requester
            .send_json(reqwest::Method::POST, &format!("{}/api/uploads", constants::LMS), &body)
            .await?;
        let upload_url = info
            .get("upload_url")
            .and_then(Value::as_str)
            .ok_or_else(|| Error::Unexpected("上传接口没有返回 upload_url".into()))?;
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name(name.to_string())
            .mime_str(content_type)
            .map_err(|_| Error::Unexpected("无效的内容类型".into()))?;
        let form = reqwest::multipart::Form::new().part("file", part);
        let (client, url) = self.requester.raw_for(upload_url)?;
        let response = client
            .put(url)
            .multipart(form)
            .send()
            .await
            .map_err(|error| Error::Network(error.to_string()))?;
        let status = response.status();
        let text = response.text().await.unwrap_or_default();
        if !status.is_success() {
            return Err(Error::Unexpected(format!(
                "上传字节失败：HTTP {} {}",
                status.as_u16(),
                text.chars().take(120).collect::<String>()
            )));
        }
        let key = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
        Ok(serde_json::json!({
            "id": info.get("id").cloned().unwrap_or(Value::Null),
            "result": key,
        }))
    }

    /// 重命名。注意服务端会再次追加原扩展名，传主干名更稳。
    pub async fn rename(&self, upload_id: u64, name: &str) -> Result<Value> {
        let body = serde_json::json!({ "name": name });
        self.requester
            .send_json(
                reqwest::Method::PUT,
                &format!("{}/api/uploads/{upload_id}", constants::LMS),
                &body,
            )
            .await
    }

    /// 删除一个文件或文件夹。
    pub async fn delete_upload(&self, upload_id: u64) -> Result<()> {
        self.requester
            .delete(&format!("{}/api/uploads/{upload_id}", constants::LMS))
            .await
            .map(|_| ())
    }

    /// 下载文件字节。
    pub async fn download(&self, upload_id: u64) -> Result<Vec<u8>> {
        self.requester
            .bytes(&format!("{}/api/uploads/{upload_id}/blob", constants::LMS))
            .await
    }

    /// 存储用量：已用 / 分配 / 可用（字节）。分配为 0 时仍可能允许上传。
    pub async fn storage(&self) -> Result<Value> {
        let used_url = format!("{}/api/user/storage-used", constants::LMS);
        let assigned_url = format!("{}/api/user/storage-assigned", constants::LMS);
        let available_url = format!("{}/api/user/available-storage", constants::LMS);
        let (used, assigned, available) = tokio::join!(
            self.requester.value(&used_url),
            self.requester.value(&assigned_url),
            self.requester.value(&available_url),
        );
        Ok(serde_json::json!({
            "used": used?.get("storage_used").cloned().unwrap_or(Value::Null),
            "assigned": assigned?.get("storage_assigned").cloned().unwrap_or(Value::Null),
            "available": available?.get("available_storage").cloned().unwrap_or(Value::Null),
        }))
    }

    /// 上传限制：支持的扩展名与各类型单文件上限（字节）。
    pub async fn upload_limits(&self) -> Result<Value> {
        let formats_url = format!("{}/api/upload/supported-formats", constants::LMS);
        let sizes_url = format!("{}/api/upload/size-constraint", constants::LMS);
        let (formats, sizes) = tokio::join!(
            self.requester.value(&formats_url),
            self.requester.value(&sizes_url),
        );
        Ok(serde_json::json!({ "formats": formats?, "sizeLimits": sizes? }))
    }
}
