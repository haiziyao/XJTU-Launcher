//! 会议室 / 空间预约：`X-Id-Token`。
//!
//! 接口清单见 `docs/api/`（按系统分册）。当前方法均为占位：
//! 返回 [`Error::NotImplemented`]，不返回演示数据。

use crate::error::{Error, Result};
use crate::http::Requester;
use serde_json::Value;

pub struct ReservationApi<'a> {
    requester: Requester<'a>,
}

impl<'a> ReservationApi<'a> {
    pub(crate) fn new(requester: Requester<'a>) -> Self {
        Self { requester }
    }

    /// 自由度入口：该域名的裸请求。
    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    /// 热门房间。
    ///
    /// 参考：`GET /reservation-back-stage/... hotRoom`。
    pub async fn hot_rooms(&self) -> Result<Value> {
        Err(Error::NotImplemented("reservation.hot_rooms"))
    }

    /// 我的预约。
    ///
    /// 参考：`GET /reservation-back-stage/... myreservation`。
    pub async fn my_reservations(&self) -> Result<Value> {
        Err(Error::NotImplemented("reservation.my_reservations"))
    }

}
