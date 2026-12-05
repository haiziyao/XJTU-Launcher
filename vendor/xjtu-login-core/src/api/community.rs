//! 自有 ApiHub（api.xjtu-launcher.cn）：社区、Team Work、论坛索引。
//!
//! 与校园服务不同，这里用社区 accessToken 鉴权；token 的获取属于上层
//! （Launcher 的 LoginContext），本内核只负责「带着它发请求」。

use crate::constants;
use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct CommunityApi<'a> {
    requester: Requester<'a>,
}

impl<'a> CommunityApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    pub fn requester(&self) -> Requester<'a> {
        self.requester
    }

    /// 论坛公开索引（无需鉴权）。
    pub async fn forum_posts(&self, limit: u32) -> Result<Value> {
        self.requester()
            .value(&format!(
                "{}/api/forum/posts?limit={limit}",
                constants::APIHUB
            ))
            .await
    }

    /// TODO：带社区 token 的鉴权接口（`/api/team/**`、`/api/me`）。
    pub async fn team_organizations(&self) -> Result<Value> {
        Err(Error::NotImplemented("community.team_organizations"))
    }
}
