//! 校车：`X-Id-Token`。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct XjbusApi<'a> {
    requester: Requester<'a>,
}

impl<'a> XjbusApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 线路。
    ///
    /// 参考：`GET /api/school/bus/line/list`。
    pub async fn lines(&self) -> Result<Value> {
        Err(Error::NotImplemented("xjbus.lines"))
    }

}
