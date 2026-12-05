//! 交大邮箱。共享 CAS 登录态，邮箱会话由当前账号上下文维护。

mod protocol;

use crate::constants;
use crate::context::{AccessMode, ContextLogin, Routing};
use crate::error::{Error, Result};
use crate::http::Requester;
use crate::transport::parse_url;
use protocol::{Mailbox, Session};
use serde_json::Value;
use std::{ops::AsyncFn, time::Duration};
use tokio::time::Instant;

const LOGIN_TIMEOUT: Duration = Duration::from_secs(20);
const INBOX: i32 = 1;

#[derive(Default)]
pub(crate) struct State {
    session: Option<Session>,
    failures: [Option<Error>; 2],
}

impl State {
    pub(crate) fn clear(&mut self, mode: AccessMode) {
        self.failures[mode as usize] = None;
        if self
            .session
            .as_ref()
            .is_some_and(|session| session.mode == mode)
        {
            self.session = None;
        }
    }

    fn failed(&mut self, mode: AccessMode, error: &Error) {
        self.failures[mode as usize] = Some(error.clone());
    }
}

/// 用于打开邮件或下载附件。邮箱标识通常为空。
#[derive(Clone, Default, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageRef {
    pub id: String,
    #[serde(default)]
    pub mailbox: String,
}

/// 邮件正文按 Coremail 的返回格式交付，HTML 由调用方安全渲染。
pub enum OpenedMessage {
    Html(String),
    Data(Value),
}

/// 附件的原始字节和服务端声明的媒体类型。
pub struct DownloadedAttachment {
    pub content_type: Option<String>,
    pub content_disposition: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutgoingAttachment {
    pub name: String,
    pub content_type: Option<String>,
    pub bytes: Vec<u8>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailDraft {
    pub to: Vec<String>,
    #[serde(default)]
    pub cc: Vec<String>,
    #[serde(default)]
    pub bcc: Vec<String>,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub is_html: bool,
    #[serde(default)]
    pub attachments: Vec<OutgoingAttachment>,
}

pub struct MailApi<'a> {
    requester: Requester<'a>,
    routing: Routing,
}

impl<'a> MailApi<'a> {
    pub(crate) fn new(requester: Requester<'a>, routing: Routing) -> Self {
        Self { requester, routing }
    }

    pub fn requester(&self) -> &Requester<'a> {
        &self.requester
    }

    fn context(&self) -> &'a ContextLogin {
        self.requester.context()
    }

    /// 通过统一身份认证建立并验证邮箱会话。
    pub async fn login(&self) -> Result<()> {
        self.login_until(Instant::now() + LOGIN_TIMEOUT).await
    }

    pub(crate) async fn prewarm(&self, deadline: Instant) -> Result<()> {
        self.login_until(deadline).await
    }

    /// 查询当前入口是否拥有可用会话，或获取最近的预热错误。
    pub async fn status(&self) -> Result<()> {
        let state = self.context().mail.lock().await;
        self.mailbox(&state).map(|_| ())
    }

    /// 文件夹和每个文件夹的计数，保留 Coremail 返回结构。
    pub async fn folders(&self) -> Result<Value> {
        self.with_session(true, async |mailbox| mailbox.folders().await)
            .await
    }

    /// 收件箱未读数。分文件夹未读数见 `folders()`。
    pub async fn unread_count(&self) -> Result<u64> {
        protocol::folder_unread(&self.folders().await?, INBOX)
    }

    /// 查询收件箱的前 20 封邮件。
    pub async fn messages(&self) -> Result<Value> {
        self.list_messages(INBOX, 0, 20).await
    }

    /// 分页查询指定文件夹。start 从 0 开始。
    pub async fn list_messages(&self, folder: i32, start: u32, limit: u32) -> Result<Value> {
        if limit == 0 {
            return Err(Error::InvalidInput("每页邮件数必须大于零"));
        }
        self.with_session(true, async |mailbox| {
            mailbox.messages(folder, start, limit).await
        })
        .await
    }

    /// 打开邮件正文，Coremail 会将其标记为已读。
    pub async fn open_message(
        &self,
        message: &MessageRef,
        part: Option<&str>,
        confirm: bool,
    ) -> Result<OpenedMessage> {
        if !confirm {
            return Err(Error::ConfirmationRequired);
        }
        protocol::validate_message(message, part)?;
        self.with_session(false, async |mailbox| {
            mailbox.open_message(message, part).await
        })
        .await
    }

    /// 下载指定附件，max_bytes 是调用方允许接收的最大大小。
    pub async fn download_attachment(
        &self,
        message: &MessageRef,
        part: &str,
        max_bytes: usize,
    ) -> Result<DownloadedAttachment> {
        protocol::validate_message(message, Some(part))?;
        if part.is_empty() || max_bytes == 0 {
            return Err(Error::InvalidInput("附件标识和下载大小上限必须有效"));
        }
        self.with_session(true, async |mailbox| {
            mailbox.attachment(message, part, max_bytes).await
        })
        .await
    }

    /// 校验发信内容。供调用方在展示发送确认前使用。
    pub fn validate_draft(draft: &MailDraft) -> Result<()> {
        protocol::validate_draft(draft)
    }

    /// 确认后提交一次发信。若服务器处理结果无法确定，返回 MailSendUncertain。
    pub async fn send(&self, draft: MailDraft, confirm: bool) -> Result<()> {
        if !confirm {
            return Err(Error::ConfirmationRequired);
        }
        Self::validate_draft(&draft)?;

        // 发信独立处理所有权，上传时直接消费附件字节。
        let mut state = self.context().mail.lock().await;
        let mailbox = self.mailbox(&state)?;
        let mode = mailbox.session.mode;
        let result = mailbox.send(draft).await;
        if let Err(error) = &result
            && session_expired(error)
        {
            state.clear(mode);
            state.failed(mode, error);
        }
        result
    }

    async fn login_until(&self, deadline: Instant) -> Result<()> {
        let mut state = self.context().mail.lock().await;
        let mode = self.preferred_mode(&state)?;
        let result = tokio::time::timeout_at(deadline, self.ensure_session(&mut state, mode)).await;
        result.unwrap_or_else(|_| {
            let error = Error::Network("邮箱会话准备超时".into());
            state.failed(mode, &error);
            Err(error)
        })
    }

    async fn ensure_session(&self, state: &mut State, mode: AccessMode) -> Result<()> {
        if let Some(session) = state.session.as_ref()
            && session.mode == mode
        {
            let route = self.context().route(mode)?;
            let mailbox = Mailbox { route, session };
            match mailbox.attributes().await {
                Ok(_) => return Ok(()),
                Err(error) if session_expired(&error) => {}
                Err(error) => {
                    if error.route_unavailable()
                        && let Some(other) = self.alternate(mode)
                    {
                        return self.activate(state, other).await;
                    }
                    return Err(error);
                }
            }
        }

        match self.activate(state, mode).await {
            Err(error) if may_switch(&error) => {
                if let Some(other) = self.alternate(mode) {
                    return self.activate(state, other).await;
                }
                Err(error)
            }
            result => result,
        }
    }

    async fn activate(&self, state: &mut State, mode: AccessMode) -> Result<()> {
        let route = self.context().route(mode)?;
        // 两条线路分开存放 Cookie，而重新 SSO 可能使另一条的 SID 失效。
        if let Some(previous) = state.session.take() {
            state.clear(previous.mode);
        }
        state.failures[mode as usize] = None;
        match Session::login(route, self.context().credentials()).await {
            Ok(session) => {
                state.session = Some(session);
                Ok(())
            }
            Err(error) => {
                state.failed(mode, &error);
                Err(error)
            }
        }
    }

    fn preferred_mode(&self, state: &State) -> Result<AccessMode> {
        if let Routing::Only(mode) = self.routing {
            self.context().route(mode)?;
            return Ok(mode);
        }
        if let Some(session) = &state.session {
            return Ok(session.mode);
        }
        let target = parse_url(constants::MAIL_SSO)?;
        Ok(self.context().select_route(Routing::Auto, &target)?.mode)
    }

    fn alternate(&self, mode: AccessMode) -> Option<AccessMode> {
        if self.routing != Routing::Auto || !self.context().allow_webvpn() {
            return None;
        }
        Some(match mode {
            AccessMode::Direct => AccessMode::Webvpn,
            AccessMode::Webvpn => AccessMode::Direct,
        })
    }

    fn mailbox<'b>(&self, state: &'b State) -> Result<Mailbox<'b>>
    where
        'a: 'b,
    {
        let mode = self.preferred_mode(state)?;
        let route = self.context().route(mode)?;
        let session = state
            .session
            .as_ref()
            .filter(|session| session.mode == mode)
            .ok_or_else(|| {
                state.failures[mode as usize]
                    .clone()
                    .unwrap_or(Error::NotLoggedIn)
            })?;
        Ok(Mailbox { route, session })
    }

    async fn with_session<T>(
        &self,
        retry: bool,
        action: impl for<'b> AsyncFn(Mailbox<'b>) -> Result<T>,
    ) -> Result<T> {
        let mut state = self.context().mail.lock().await;
        let mailbox = self.mailbox(&state)?;
        let mode = mailbox.session.mode;
        let result = action(mailbox).await;
        let Err(error) = &result else {
            return result;
        };
        let alternate = match error {
            error if session_expired(error) => {
                state.clear(mode);
                state.failed(mode, error);
                retry.then_some(mode)
            }
            error if retry && error.route_unavailable() => self.alternate(mode),
            _ => None,
        };
        let Some(next) = alternate else {
            return result;
        };
        tokio::time::timeout(LOGIN_TIMEOUT, async {
            if next == mode {
                self.ensure_session(&mut state, next).await
            } else {
                self.activate(&mut state, next).await
            }
        })
        .await
        .map_err(|_| Error::Network("邮箱会话续期超时".into()))??;
        let mailbox = self.mailbox(&state)?;
        let mode = mailbox.session.mode;
        let result = action(mailbox).await;
        if let Err(error) = &result
            && session_expired(error)
        {
            state.clear(mode);
            state.failed(mode, error);
        }
        result
    }
}

fn session_expired(error: &Error) -> bool {
    matches!(error, Error::NotLoggedIn | Error::WebvpnExpired)
}

fn may_switch(error: &Error) -> bool {
    error.route_unavailable() || matches!(error, Error::UnsupportedRoute | Error::WebvpnExpired)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mail_api_requires_confirmation_for_state_changes() {
        let context = ContextLogin::new("fixture", None);
        let mail = context.api().mail();
        let message = MessageRef {
            id: "fixture-message".into(),
            mailbox: String::new(),
        };
        let draft = MailDraft {
            to: vec!["recipient@example.invalid".into()],
            cc: vec![],
            bcc: vec![],
            subject: "Fixture".into(),
            body: String::new(),
            is_html: false,
            attachments: vec![],
        };
        assert!(matches!(
            mail.open_message(&message, None, false).await,
            Err(Error::ConfirmationRequired)
        ));
        assert!(matches!(
            mail.send(draft, false).await,
            Err(Error::ConfirmationRequired)
        ));
    }

    #[tokio::test]
    async fn unprepared_mail_does_not_authenticate_on_read() {
        let context = ContextLogin::new("fixture", None);
        assert!(matches!(
            context.api().mail().messages().await,
            Err(Error::NotLoggedIn)
        ));
        assert!(matches!(
            context.api_direct().mail().folders().await,
            Err(Error::NotLoggedIn)
        ));
        assert!(matches!(
            context.api_webvpn().unwrap().mail().status().await,
            Err(Error::NotLoggedIn)
        ));
    }
}
