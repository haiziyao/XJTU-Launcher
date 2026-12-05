//! 管理一个校园账号的直连和 WebVPN 会话。

use crate::api::{Api, mail};
use crate::auth::Credentials;
use crate::constants;
use crate::error::{Error, Result};
use crate::session::Route;
use crate::transport::{Transport, parse_url};
use crate::webvpn;
use url::Url;
use zeroize::Zeroizing;

pub use crate::session::Service;
pub use crate::transport::AccessMode;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Routing {
    Auto,
    Only(AccessMode),
}

/// 登录时准备各路由的会话，随后通过 API 入口发送请求。
pub struct ContextLogin {
    username: String,
    password: Option<Zeroizing<String>>,
    device_id: String,
    routing: Routing,
    direct: Route,
    vpn: Option<Route>,
    pub(crate) mail: tokio::sync::Mutex<mail::State>,
}

impl ContextLogin {
    pub fn new(username: impl Into<String>, password: Option<String>) -> Self {
        Self {
            username: username.into(),
            password: password.map(Zeroizing::new),
            device_id: hex::encode(rand::random::<[u8; 16]>()),
            routing: Routing::Auto,
            direct: Route::new(AccessMode::Direct, Transport::new()),
            vpn: Some(Route::new(AccessMode::Webvpn, Transport::new())),
            mail: tokio::sync::Mutex::new(mail::State::default()),
        }
    }

    pub fn username(&self) -> &str {
        &self.username
    }

    pub fn password(&self) -> Option<&str> {
        self.password.as_ref().map(|value| value.as_str())
    }

    /// 自定义稳定的设备标识，便于 Launcher 复用现有设备身份。
    pub fn set_device_id(&mut self, device_id: impl Into<String>) -> Result<()> {
        let device_id = device_id.into();
        if device_id.len() != 32 || !device_id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(Error::Login("设备标识应为 32 位十六进制字符".into()));
        }
        self.device_id = device_id;
        Ok(())
    }

    /// 返回默认入口的固定模式；自动选路时返回偏好的直连。
    pub fn mode(&self) -> AccessMode {
        match self.routing {
            Routing::Auto => AccessMode::Direct,
            Routing::Only(mode) => mode,
        }
    }

    /// 固定 `api()` 的默认路由，保留已有调用方式。
    pub fn set_mode(&mut self, mode: AccessMode) {
        self.routing = Routing::Only(mode);
    }

    pub fn use_auto_routing(&mut self) {
        self.routing = Routing::Auto;
    }

    pub fn allow_webvpn(&self) -> bool {
        self.vpn.is_some()
    }

    /// 关闭时清除内核的 WebVPN 会话；再次开启后由登录预热。
    pub fn set_allow_webvpn(&mut self, allow: bool) {
        if allow {
            self.vpn
                .get_or_insert_with(|| Route::new(AccessMode::Webvpn, Transport::new()));
        } else {
            self.vpn = None;
            self.mail.get_mut().clear(AccessMode::Webvpn);
        }
    }

    pub fn api(&self) -> Api<'_> {
        Api::new(self, self.routing)
    }

    pub fn api_direct(&self) -> Api<'_> {
        Api::new(self, Routing::Only(AccessMode::Direct))
    }

    pub fn api_webvpn(&self) -> Result<Api<'_>> {
        self.route(AccessMode::Webvpn)?;
        Ok(Api::new(self, Routing::Only(AccessMode::Webvpn)))
    }

    /// 预热并验证各站点会话。
    ///
    /// - 有保存密码：重放 CAS 服务登录，再判定所有站点。
    /// - 没有密码（调用方只交了快照）：直接用 Cookie 验证，不重放 CAS，
    ///   这样既快又和「拿着快照自己发请求」的语义一致。
    pub async fn login(&mut self) -> Result<()> {
        let credentials = self.credentials();
        if self.password.is_none() {
            self.verify_sites().await
        } else {
            if let Some(vpn) = &self.vpn {
                tokio::join!(self.direct.prewarm(credentials), vpn.prewarm(credentials));
            } else {
                self.direct.prewarm(credentials).await;
            }
            self.judge_sites()
        }
    }

    /// 只用已有 Cookie 验证每一条路由上的所有站点。
    ///
    /// 验证失败时再用现有 CAS 会话做一次 SSO（`auth::service`），
    /// 新站（`lms-new`）往往需要这样才能拿到自己的会话。
    pub async fn verify_sites(&mut self) -> Result<()> {
        for mode in [AccessMode::Direct, AccessMode::Webvpn] {
            let Some(route) = (match mode {
                AccessMode::Direct => Some(&self.direct),
                AccessMode::Webvpn => self.vpn.as_ref(),
            }) else {
                continue;
            };
            for service in Service::ALL {
                // 只验证，不做 SSO 重登：重登会走 CAS，可能重置旧站的会话。
                let _ = route.verify(service).await;
            }
            if self.judge_sites().is_ok() {
                return Ok(());
            }
        }
        self.judge_sites()
    }

    /// 判定登录是否可用：**旧站（`lms`）通过即可**。
    ///
    /// 新站（`lms-new`）是独立登录体系，旧站的会话带不过去；它只在旧站
    /// 没有对应接口时才会被调用，因此不作为登录是否成功的条件，只记录状态。
    fn judge_sites(&self) -> Result<()> {
        let mut first_error: Option<Error> = None;
        for route in std::iter::once(&self.direct).chain(self.vpn.iter()) {
            match route.site(Service::Lms).result {
                Ok(()) => return Ok(()),
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some(error);
                    }
                }
            }
        }
        Err(first_error.unwrap_or(Error::NotLoggedIn))
    }

    /// 登录并预热 WebVPN，随后将默认入口固定到该路由。
    pub async fn use_webvpn(&mut self) -> Result<()> {
        let deadline = tokio::time::Instant::now() + crate::session::PREWARM_TIMEOUT;
        let vpn = self.route(AccessMode::Webvpn)?;
        vpn.prewarm(self.credentials()).await;
        let campus = vpn.can_login();
        if self.api_webvpn()?.mail().prewarm(deadline).await.is_err() {
            campus?;
        }
        self.set_mode(AccessMode::Webvpn);
        Ok(())
    }

    /// 查询某条路由的基础认证状态。
    pub fn gateway_status(&self, mode: AccessMode) -> Result<()> {
        self.route(mode)?.gateway_status()
    }

    /// 查询站点会话的最近预热或续期结果。
    pub fn service_status(&self, mode: AccessMode, service: Service) -> Result<()> {
        self.route(mode)?.site(service).result
    }

    /// 显式续期指定服务。并发续期共享一次认证结果。
    pub async fn renew(&self, mode: AccessMode, service: Service) -> Result<()> {
        let route = self.route(mode)?;
        route
            .renew(service, route.site(service).revision, self.credentials())
            .await
    }

    /// 导出独立路由的 Cookie。快照含敏感信息，由调用方保管。
    pub fn export_cookies(&self, mode: AccessMode) -> Result<String> {
        self.route(mode)?.transport.snapshot()
    }

    /// 恢复独立路由的 Cookie。后续 `login()` 会预热并验证会话。
    pub fn import_cookies(&mut self, mode: AccessMode, snapshot: &str) -> Result<()> {
        self.route(mode)?;
        let route = Route::new(mode, Transport::from_snapshot(snapshot)?);
        self.mail.get_mut().clear(mode);
        match mode {
            AccessMode::Direct => self.direct = route,
            AccessMode::Webvpn => self.vpn = Some(route),
        }
        Ok(())
    }

    /// 导入调用方已经验证过的 Cookie 快照，并直接标记路由可用，不发起探测请求。
    ///
    /// 适用于同一份会话已被别处确认有效的场景（例如本机挂载服务：每个请求都
    /// 重建上下文，如果每次都跑一遍站点验证，延迟会翻几倍）。快照若已过期，
    /// 首个业务请求仍会返回 `NotLoggedIn`，由调用方按正常流程续期。
    pub fn adopt_cookies(&mut self, mode: AccessMode, snapshot: &str) -> Result<()> {
        self.import_cookies(mode, snapshot)?;
        self.route(mode)?.adopt();
        Ok(())
    }

    /// 解析默认入口将使用的实际请求地址。
    pub fn resolve(&self, url: &str) -> Result<Url> {
        self.api().requester().resolve(url)
    }

    pub(crate) fn credentials(&self) -> Credentials<'_> {
        Credentials {
            username: &self.username,
            password: self.password(),
            device_id: &self.device_id,
        }
    }

    pub(crate) fn route(&self, mode: AccessMode) -> Result<&Route> {
        match mode {
            AccessMode::Direct => Ok(&self.direct),
            AccessMode::Webvpn => self.vpn.as_ref().ok_or(Error::WebvpnDisabled),
        }
    }

    pub(crate) fn target(&self, routing: Routing, url: &str) -> Result<Url> {
        let url = parse_url(url)?;
        if !constants::webvpn_host(&url) {
            return Ok(url);
        }
        if !self.allow_webvpn() {
            return Err(Error::WebvpnDisabled);
        }
        if routing == Routing::Only(AccessMode::Webvpn)
            && constants::at_origin(&url, constants::WEBVPN)
        {
            let logical = webvpn::logical(&url)?;
            if !constants::webvpn_host(&logical) {
                return Ok(logical);
            }
        }
        Err(Error::UnsupportedRoute)
    }

    pub(crate) fn select_route(&self, routing: Routing, url: &Url) -> Result<&Route> {
        let service = Service::for_url(url);
        if let Routing::Only(mode) = routing {
            let route = self.route(mode)?;
            if mode == AccessMode::Webvpn && !webvpn::supports(url) {
                return Err(Error::UnsupportedRoute);
            }
            if let Some(service) = service {
                route.site(service).result?;
            }
            return Ok(route);
        }

        let Some(service) = service else {
            let vpn_ready = self
                .vpn
                .as_ref()
                .is_some_and(|vpn| vpn.gateway_status().is_ok());
            if webvpn::supports(url) && self.direct.gateway_status().is_err() && vpn_ready {
                return self.route(AccessMode::Webvpn);
            }
            return Ok(&self.direct);
        };

        let direct = self.direct.site(service);
        let Some(vpn) = &self.vpn else {
            return direct.result.map(|()| &self.direct);
        };
        let vpn_status = vpn.site(service).result;
        if direct.result.is_ok() && (!direct.cooling_down() || vpn_status.is_err()) {
            return Ok(&self.direct);
        }
        if vpn_status.is_ok() {
            return Ok(vpn);
        }
        combine(direct.result, vpn_status).map(|()| &self.direct)
    }
}

fn combine(direct: Result<()>, vpn: Result<()>) -> Result<()> {
    match (direct, vpn) {
        (Ok(()), _) | (_, Ok(())) => Ok(()),
        (Err(error), Err(vpn_error))
            if error.route_unavailable()
                && !vpn_error.route_unavailable()
                && !matches!(vpn_error, Error::NotLoggedIn) =>
        {
            Err(vpn_error)
        }
        (Err(error), _) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lms_profile() -> String {
        format!("{}{}", constants::LMS, constants::LMS_PROFILE)
    }

    #[test]
    fn auto_selects_by_service_and_explicit_routes_stay_fixed() {
        let context = ContextLogin::new("test", None);
        let direct = context.route(AccessMode::Direct).unwrap();
        let vpn = context.route(AccessMode::Webvpn).unwrap();
        direct.set_status(Service::Lms, Err(Error::Network("直连不可达".into())));
        direct.set_status(Service::LmsNew, Ok(()));
        vpn.set_status(Service::Lms, Ok(()));

        assert!(constants::webvpn_host(
            &context.resolve(&lms_profile()).unwrap()
        ));
        assert!(constants::at_origin(
            &context.resolve(constants::LMS_NEW).unwrap(),
            constants::LMS_NEW
        ));
        assert!(matches!(
            context.api_direct().requester().raw_for(&lms_profile()),
            Err(Error::Network(_))
        ));
        assert!(matches!(
            context
                .api_webvpn()
                .unwrap()
                .requester()
                .raw_for(constants::LMS_NEW),
            Err(Error::NotLoggedIn)
        ));
        assert!(constants::at_origin(
            &context.resolve(constants::APIHUB).unwrap(),
            constants::APIHUB
        ));
    }

    #[test]
    fn disabling_vpn_applies_to_resolution_and_explicit_apis() {
        let mut context = ContextLogin::new("test", None);
        context.set_allow_webvpn(false);
        assert!(matches!(context.api_webvpn(), Err(Error::WebvpnDisabled)));
        assert!(matches!(
            context.resolve(constants::WEBVPN),
            Err(Error::WebvpnDisabled)
        ));
        assert!(matches!(
            context.resolve("http://webvpn.xjtu.edu.cn:8080"),
            Err(Error::WebvpnDisabled)
        ));
        assert!(matches!(
            context.export_cookies(AccessMode::Webvpn),
            Err(Error::WebvpnDisabled)
        ));
        assert!(constants::at_origin(
            &context.resolve(constants::APIHUB).unwrap(),
            constants::APIHUB
        ));
    }

    #[test]
    fn temporary_direct_failure_does_not_disable_the_fixed_direct_route() {
        let context = ContextLogin::new("test", None);
        let direct = context.route(AccessMode::Direct).unwrap();
        let vpn = context.route(AccessMode::Webvpn).unwrap();
        direct.set_status(Service::Lms, Ok(()));
        vpn.set_status(Service::Lms, Ok(()));
        assert!(constants::at_origin(
            &context.resolve(&lms_profile()).unwrap(),
            constants::LMS
        ));

        let revision = direct.site(Service::Lms).revision;
        direct.set_reachable(Service::Lms, revision, false);
        assert!(constants::webvpn_host(
            &context.resolve(&lms_profile()).unwrap()
        ));
        let (_, fixed) = context
            .api_direct()
            .requester()
            .raw_for(&lms_profile())
            .unwrap();
        assert!(constants::at_origin(&fixed, constants::LMS));
        direct.set_reachable(Service::Lms, revision, true);
        assert!(constants::at_origin(
            &context.resolve(&lms_profile()).unwrap(),
            constants::LMS
        ));
    }

    #[tokio::test]
    async fn an_unprepared_site_never_starts_lazy_authentication() {
        let context = ContextLogin::new("test", None);
        assert!(matches!(
            context.api().lms().profile().await,
            Err(Error::NotLoggedIn)
        ));
    }

    #[tokio::test]
    async fn a_waiting_renewal_reuses_the_published_result() {
        let context = ContextLogin::new("test", None);
        let direct = context.route(AccessMode::Direct).unwrap();
        let seen = direct.site(Service::Lms).revision;
        direct.set_status(Service::Lms, Err(Error::MfaRequired));
        let latest = direct.site(Service::Lms).revision;
        let (a, b) = tokio::join!(
            direct.renew(Service::Lms, seen, context.credentials()),
            direct.renew(Service::Lms, seen, context.credentials()),
        );
        assert!(matches!(a, Err(Error::MfaRequired)));
        assert!(matches!(b, Err(Error::MfaRequired)));
        assert_eq!(direct.site(Service::Lms).revision, latest);
    }
}
