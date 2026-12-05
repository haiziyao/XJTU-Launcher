//! 按域名分组的 api 包。
//!
//! 每组两种用法：
//! - 成品方法：`api.lms().courses().await?`
//! - 退回到请求器：`api.requester().text(url).await?`

pub mod community;
pub mod dzpz;
pub mod egc;
pub mod jwapp;
pub mod jwxt;
pub mod library;
pub mod lms;
pub mod mail;
pub mod message;
pub mod ncard;
pub mod qms;
pub mod reservation;
pub mod transaction;
pub mod xjbus;
pub mod xkfw;
pub mod ywtb;

use crate::context::{ContextLogin, Routing};
use crate::http::Requester;

/// 一次登录上下文的 api 入口。
pub struct Api<'a> {
    ctx: &'a ContextLogin,
    routing: Routing,
}

impl<'a> Api<'a> {
    pub(crate) fn new(ctx: &'a ContextLogin, routing: Routing) -> Self {
        Self { ctx, routing }
    }

    /// 回到上下文本身（需要模式、学号等）。
    pub fn context(&self) -> &'a ContextLogin {
        self.ctx
    }

    /// 自由度入口：拿请求器自己发请求。
    pub fn requester(&self) -> Requester<'a> {
        Requester::new(self.ctx, self.routing)
    }

    pub fn lms(&self) -> lms::LmsApi<'a> {
        lms::LmsApi::new(self.requester())
    }

    pub fn jwapp(&self) -> jwapp::JwappApi<'a> {
        jwapp::JwappApi::new(self.requester())
    }

    pub fn library(&self) -> library::LibraryApi<'a> {
        library::LibraryApi::new(self.requester())
    }

    pub fn community(&self) -> community::CommunityApi<'a> {
        community::CommunityApi::new(self.requester())
    }

    pub fn jwxt(&self) -> jwxt::JwxtApi<'a> {
        jwxt::JwxtApi::new(self.requester())
    }

    pub fn xkfw(&self) -> xkfw::XkfwApi<'a> {
        xkfw::XkfwApi::new(self.requester())
    }

    pub fn ywtb(&self) -> ywtb::YwtbApi<'a> {
        ywtb::YwtbApi::new(self.requester())
    }

    pub fn mail(&self) -> mail::MailApi<'a> {
        mail::MailApi::new(self.requester(), self.routing)
    }

    pub fn ncard(&self) -> ncard::NcardApi<'a> {
        ncard::NcardApi::new(self.requester())
    }

    pub fn egc(&self) -> egc::EgcApi<'a> {
        egc::EgcApi::new(self.requester())
    }

    pub fn reservation(&self) -> reservation::ReservationApi<'a> {
        reservation::ReservationApi::new(self.requester())
    }

    pub fn xjbus(&self) -> xjbus::XjbusApi<'a> {
        xjbus::XjbusApi::new(self.requester())
    }

    pub fn message(&self) -> message::MessageApi<'a> {
        message::MessageApi::new(self.requester())
    }

    pub fn transaction(&self) -> transaction::TransactionApi<'a> {
        transaction::TransactionApi::new(self.requester())
    }

    pub fn dzpz(&self) -> dzpz::DzpzApi<'a> {
        dzpz::DzpzApi::new(self.requester())
    }

    pub fn qms(&self) -> qms::QmsApi<'a> {
        qms::QmsApi::new(self.requester())
    }
}
