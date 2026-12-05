//! 消息中心：`X-Id-Token`。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct MessageApi<'a> {
    requester: Requester<'a>,
}

impl<'a> MessageApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 应用消息。
    ///
    /// 参考：`GET /center/api/v1/instantMessage/getAppMessageList/new`。
    pub async fn app_messages(&self) -> Result<Value> {
        Err(Error::NotImplemented("message.app_messages"))
    }

}
