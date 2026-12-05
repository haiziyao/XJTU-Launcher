//! 教务系统（金智 jwapp）：课表、成绩、考试、培养方案、学籍。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct JwxtApi<'a> {
    requester: Requester<'a>,
}

impl<'a> JwxtApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 课表。
    ///
    /// 参考：`GET /jwapp/sys/... 课表接口`。
    pub async fn timetable(&self) -> Result<Value> {
        Err(Error::NotImplemented("jwxt.timetable"))
    }

    /// 成绩。
    ///
    /// 参考：`GET /jwapp/sys/... 成绩查询`。
    pub async fn scores(&self) -> Result<Value> {
        Err(Error::NotImplemented("jwxt.scores"))
    }

    /// 考试安排。
    ///
    /// 参考：`GET /jwapp/sys/... 考试查询`。
    pub async fn exams(&self) -> Result<Value> {
        Err(Error::NotImplemented("jwxt.exams"))
    }

}
