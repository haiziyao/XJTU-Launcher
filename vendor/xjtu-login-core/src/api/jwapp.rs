//! 教务处（dean.xjtu.edu.cn）。TODO：课表、成绩、考试安排等接口待移植。

use crate::context::ContextLogin;
use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct JwappApi<'a> {
    requester: Requester<'a>,
}

impl<'a> JwappApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    pub fn context(&self) -> &'a ContextLogin {
        self.requester.context()
    }

    pub fn requester(&self) -> Requester<'a> {
        self.requester
    }

    pub async fn timetable(&self) -> Result<Value> {
        Err(Error::NotImplemented("jwapp.timetable"))
    }

    pub async fn scores(&self) -> Result<Value> {
        Err(Error::NotImplemented("jwapp.scores"))
    }
}
