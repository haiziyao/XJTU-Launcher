//! 加餐券 / 卡券：CAS `SW-OC-*` code → `POST /sso/login` 换 JWT。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct EgcApi<'a> {
    requester: Requester<'a>,
}

impl<'a> EgcApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 券列表。
    ///
    /// 参考：`GET /... 券类型与分页`。
    pub async fn coupons(&self) -> Result<Value> {
        Err(Error::NotImplemented("egc.coupons"))
    }

}
