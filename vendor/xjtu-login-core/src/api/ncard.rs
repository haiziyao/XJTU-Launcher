//! 校园卡（慧新e校）：`synjones-auth: bearer <JWT>`，需移动端 UA。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct NcardApi<'a> {
    requester: Requester<'a>,
}

impl<'a> NcardApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 余额。
    ///
    /// 参考：`GET /... queryCard`。
    pub async fn balance(&self) -> Result<Value> {
        Err(Error::NotImplemented("ncard.balance"))
    }

    /// 账单。
    ///
    /// 参考：`GET /... 账单列表`。
    pub async fn bills(&self) -> Result<Value> {
        Err(Error::NotImplemented("ncard.bills"))
    }

}
