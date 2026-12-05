//! 图书馆（org.xjtu.edu.cn）。TODO：借阅、座位预约、检索等接口待移植。

use crate::context::ContextLogin;
use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct LibraryApi<'a> {
    requester: Requester<'a>,
}

impl<'a> LibraryApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    pub fn context(&self) -> &'a ContextLogin {
        self.requester.context()
    }

    pub fn requester(&self) -> Requester<'a> {
        self.requester
    }

    pub async fn loans(&self) -> Result<Value> {
        Err(Error::NotImplemented("library.loans"))
    }
}
