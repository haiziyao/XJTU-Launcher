//! 智慧督导 / 评教：问卷为服务端渲染 HTML，提交走 PUT。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct QmsApi<'a> {
    requester: Requester<'a>,
}

impl<'a> QmsApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 评教计划。
    ///
    /// 参考：`GET /api/qms/courses/{course}/student-evaluation/plans`。
    pub async fn plans(&self) -> Result<Value> {
        Err(Error::NotImplemented("qms.plans"))
    }

}
