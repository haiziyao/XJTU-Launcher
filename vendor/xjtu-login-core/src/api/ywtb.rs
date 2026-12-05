//! 办事大厅：所有业务接口用 `X-Id-Token`。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct YwtbApi<'a> {
    requester: Requester<'a>,
}

impl<'a> YwtbApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 服务列表。
    ///
    /// 参考：`GET /portal-api/v2/service/showAll`。
    pub async fn services(&self) -> Result<Value> {
        Err(Error::NotImplemented("ywtb.services"))
    }

    /// 院系信息。
    ///
    /// 参考：`GET /portal-api/v2/dataService/getUserDepart?ticket=`。
    pub async fn user_depart(&self) -> Result<Value> {
        Err(Error::NotImplemented("ywtb.user_depart"))
    }

}
