//! 公共错误类型。会话状态和选路使用错误类型判断原因。

#[derive(Clone, Debug, thiserror::Error)]
pub enum Error {
    #[error("尚未登录或会话已失效")]
    NotLoggedIn,
    #[error("缺少校园账号或密码")]
    MissingCredentials,
    #[error("校园登录需要验证码")]
    CaptchaRequired,
    #[error("校园登录需要二次验证")]
    MfaRequired,
    #[error("校园登录需要确认学籍身份")]
    IdentityRequired,
    #[error("登录失败：{0}")]
    Login(String),
    #[error("网络错误：{0}")]
    Network(String),
    #[error("服务暂不可用（HTTP {0}）")]
    ServiceUnavailable(u16),
    #[error("当前账号无权访问该服务")]
    PermissionDenied,
    #[error("WebVPN 已禁用")]
    WebvpnDisabled,
    #[error("目标地址不支持该访问模式")]
    UnsupportedRoute,
    #[error("WebVPN 门户会话已失效")]
    WebvpnExpired,
    #[error("服务返回了非预期数据：{0}")]
    Unexpected(String),
    #[error("地址无效：{0}")]
    Url(String),
    #[error("无法读取或导出会话快照")]
    SessionSnapshot,
    #[error("请求参数无效：{0}")]
    InvalidInput(&'static str),
    #[error("此操作需要用户确认")]
    ConfirmationRequired,
    #[error("发信结果未知，请核对已发送邮件")]
    MailSendUncertain,
    #[error("尚未实现：{0}")]
    NotImplemented(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn route_unavailable(&self) -> bool {
        matches!(self, Self::Network(_) | Self::ServiceUnavailable(_))
    }
}
