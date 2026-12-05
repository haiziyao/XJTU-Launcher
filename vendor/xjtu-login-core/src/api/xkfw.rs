//! 选课系统：额外需要 `token` 请求头，登录用 DES + 图形验证码。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct XkfwApi<'a> {
    requester: Requester<'a>,
}

impl<'a> XkfwApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 选课轮次。
    ///
    /// 参考：`GET /xsxkapp/... 轮次列表`。
    pub async fn rounds(&self) -> Result<Value> {
        Err(Error::NotImplemented("xkfw.rounds"))
    }

    /// 已选课程。
    ///
    /// 参考：`GET /xsxkapp/... 已选结果`。
    pub async fn selected(&self) -> Result<Value> {
        Err(Error::NotImplemented("xkfw.selected"))
    }

    /// 可选课程。
    ///
    /// 参考：`GET /xsxkapp/... 课程列表`。
    pub async fn courses(&self) -> Result<Value> {
        Err(Error::NotImplemented("xkfw.courses"))
    }

}
