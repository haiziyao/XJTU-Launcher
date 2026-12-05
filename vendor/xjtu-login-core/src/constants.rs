//! 所有对外地址集中在这里，业务代码不写死域名或 IP。

pub const CAS: &str = "https://login.xjtu.edu.cn";
pub const YWTB: &str = "https://ywtb.xjtu.edu.cn";
pub const LMS: &str = "https://lms.xjtu.edu.cn";
pub const LMS_NEW: &str = "https://lms-new.xjtu.edu.cn";
pub const LMS_MEDIA: &str = "https://media.xjtu.edu.cn";
pub const JWAPP: &str = "https://dean.xjtu.edu.cn";
/// 图书馆入口走统一身份网关，等同于 [`ORG`]；保留旧名以免破坏调用方。
pub const LIBRARY: &str = ORG;
pub const CARD: &str = "https://ncard.xjtu.edu.cn";
pub const WEBVPN: &str = "https://webvpn.xjtu.edu.cn";
pub const APIHUB: &str = "https://api.xjtu-launcher.cn";

/// 统一身份 OAuth2 网关：`/openplatform/oauth/authorize?appId=` → CAS。
pub const ORG: &str = "https://org.xjtu.edu.cn";

/// 教务系统（金智 jwapp）：课表、成绩、考试、培养方案、学籍。
pub const JWXT: &str = "https://jwxt.xjtu.edu.cn";

/// 选课系统：额外需要 `token` 请求头，登录用 DES + 图形验证码。
pub const XKFW: &str = "https://xkfw.xjtu.edu.cn";

/// 智慧督导 / 评教（问卷为服务端渲染 HTML，提交走 PUT）。
pub const QMS: &str = "https://qms.xjtu.edu.cn";

/// 电子成绩单（泛微）。
pub const DZPZ: &str = "https://dzpz.xjtu.edu.cn";

/// 加餐券 / 卡券：CAS `SW-OC-*` code → `POST /sso/login` 换 JWT。
pub const EGC: &str = "https://egc.xjtu.edu.cn";

/// 消息中心（`X-Id-Token`）。
pub const MESSAGE: &str = "https://message-service.xjtu.edu.cn";

/// 待办（`X-Id-Token`）。
pub const TRANSACTION: &str = "https://transaction.xjtu.edu.cn";

/// 会议室 / 空间预约（`X-Id-Token`）。
pub const RESERVATION: &str = "https://reservation.xjtu.edu.cn";

/// 校车（`X-Id-Token`）。
pub const XJBUS: &str = "https://xjbus.xjtu.edu.cn";

/// 学生邮箱（Coremail XT）：会话 = URL 的 `sid` + `Coremail` cookie，可由 ywtb 的 CAS 免密换取。
pub const STU_MAIL: &str = "https://stu.xjtu.edu.cn";

/// 教工邮箱（Coremail 实例）。
pub const STAFF_MAIL: &str = "https://mail.xjtu.edu.cn";

/// 教工邮箱的另一入口。
pub const STAFF_WEBMAIL: &str = "https://webmail.xjtu.edu.cn";
pub(crate) const MAIL_ORIGINS: [&str; 3] = [STU_MAIL, STAFF_MAIL, STAFF_WEBMAIL];

/// 办事大厅里换取邮箱会话的入口（CAS SSO）。
pub const MAIL_SSO: &str = "https://ywtb.xjtu.edu.cn/dataService/email/sso/login?type=pc";

/// 网络缴费（目前只记录入口）。
pub const WXJF: &str = "https://wxjf.xjtu.edu.cn";

/// 图书馆门户。
pub const LIBRARY_PORTAL: &str = "https://www.lib.xjtu.edu.cn";

/// 图书馆智能网关。
pub const LIBRARY_STAT: &str = "https://stat.lib.xjtu.edu.cn";

/// 统一身份 OAuth2 的常见 appId。
pub const OAUTH_SPORTS: &str = "1439";
pub const OAUTH_MEETING: &str = "1405";
pub const OAUTH_FOREIGN: &str = "1097";
pub const OAUTH_LAB: &str = "1615";
pub const OAUTH_ACADEMIC: &str = "1508";

pub(crate) const LIBRARY_SEAT: &str = "http://rg.lib.xjtu.edu.cn:8086";
pub(crate) const SPORTS_VENUE: &str = "http://202.117.17.144:8080";
pub(crate) const GSTE_HTTP: &str = "http://gste.xjtu.edu.cn";
/// 思源学堂与 CAS 之间的 Keycloak 登录网关。
pub(crate) const LMS_IDENTITY: &str = "https://identity1.xjtu.edu.cn";
pub(crate) const LMS_PROFILE: &str = "/api/profile";
pub(crate) const WEBVPN_USER_INFO: &str = "/user/info";
pub const WEBVPN_KEY: &[u8; 16] = b"wrdvpnisthebest!";

pub(crate) fn at_origin(url: &url::Url, origin: &str) -> bool {
    url.origin().ascii_serialization() == origin
}

pub(crate) fn webvpn_host(url: &url::Url) -> bool {
    url.host_str() == WEBVPN.strip_prefix("https://")
}

pub(crate) fn campus_origin(url: &url::Url) -> bool {
    trusted_https(url) || service_http(url)
}

pub(crate) fn trusted_https(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(443)
        && ([
            XKFW,
            QMS,
            DZPZ,
            WXJF,
            LIBRARY_PORTAL,
            LIBRARY_STAT,
            LMS_IDENTITY,
        ]
        .iter()
        .chain(MAIL_ORIGINS.iter())
        .any(|origin| at_origin(url, origin))
            || matches!(
                url.host_str(),
                Some(
                    "login.xjtu.edu.cn"
                    | "webvpn.xjtu.edu.cn"
                    | "bk-kq.xjtu.edu.cn"
                    | "yjs-kq.xjtu.edu.cn"
                    | "ywtb.xjtu.edu.cn"
                    | "authx-service.xjtu.edu.cn"
                    | "jwxt.xjtu.edu.cn"
                    // Mobile academic system. Its OAuth landing is registered
                    // on plain HTTP; the token is captured without fetching it.
                    | "jwapp.xjtu.edu.cn"
                    // Graduate academic system. Its SSO callback arrives on
                    // plain HTTP; the adapter reads only the code and fetches
                    // the https page itself, never the HTTP body.
                    | "gmis.xjtu.edu.cn"
                    | "dean.xjtu.edu.cn"
                    | "cas.xjtu.edu.cn"
                    | "egc.xjtu.edu.cn"
                    | "jiaocai.lib.xjtu.edu.cn"
                    | "portal.chaoxing.com"
                    | "org.xjtu.edu.cn"
                    | "ncard.xjtu.edu.cn"
                    | "tyxylp.xjtu.edu.cn"
                    | "hello.xjtu.edu.cn"
                    | "lms.xjtu.edu.cn"
                    | "lms-new.xjtu.edu.cn"
                    // Course attachments. The LMS blob endpoint redirects here;
                    // the adapter still checks the exact origin and path first.
                    | "media.xjtu.edu.cn"
                    // Services reached from 移动交通大学. Each keeps its own
                    // CAS session; the app only links to them.
                    | "superapp.xjtu.edu.cn"
                    | "transaction.xjtu.edu.cn"
                    | "message-service.xjtu.edu.cn"
                    | "reservation.xjtu.edu.cn"
                    | "xjbus.xjtu.edu.cn"
                    | "formflow.xjtu.edu.cn"
                )
            ))
}

/// The library seat system and the sports venue system only answer over plain
/// HTTP on fixed ports. Keep this exception to their exact origins. WebVPN maps
/// them as `http-<port>` paths, which is how both are reachable off campus.
pub(crate) fn service_http(url: &url::Url) -> bool {
    url.username().is_empty()
        && url.password().is_none()
        && [LIBRARY_SEAT, SPORTS_VENUE, GSTE_HTTP]
            .iter()
            .any(|origin| at_origin(url, origin))
}
