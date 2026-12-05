//! 待办：`X-Id-Token`。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct TransactionApi<'a> {
    requester: Requester<'a>,
}

impl<'a> TransactionApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 待办数量。
    ///
    /// 参考：`GET /ttc/v1/count/ttcCount`。
    pub async fn todo_count(&self) -> Result<Value> {
        Err(Error::NotImplemented("transaction.todo_count"))
    }

    /// 我的待办。
    ///
    /// 参考：`GET /ttc/api/ttc/center-list/getUserByToken`。
    pub async fn my_todo(&self) -> Result<Value> {
        Err(Error::NotImplemented("transaction.my_todo"))
    }

}
