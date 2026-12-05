//! 访问路由各自保留 Cookie 和预热结果，并协调会话更新。

use crate::auth::{self, Credentials};
use crate::constants;
use crate::error::{Error, Result};
use crate::transport::{AccessMode, Transport};
use std::sync::RwLock;
use std::time::{Duration, Instant};
use tokio::sync::Mutex;

pub(crate) const PREWARM_TIMEOUT: Duration = Duration::from_secs(30);
const STEP_TIMEOUT: Duration = Duration::from_secs(10);
const NETWORK_COOLDOWN: Duration = Duration::from_secs(30);

/// 内核支持预热的认证服务。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Lms,
    LmsNew,
}

impl Service {
    pub(crate) const ALL: [Self; 2] = [Self::Lms, Self::LmsNew];

    pub(crate) fn for_url(url: &url::Url) -> Option<Self> {
        if constants::at_origin(url, constants::LMS_MEDIA) {
            return Some(Self::Lms);
        }
        Self::ALL
            .into_iter()
            .find(|service| constants::at_origin(url, service.origin()))
    }

    pub(crate) fn origin(self) -> &'static str {
        match self {
            Self::Lms => constants::LMS,
            Self::LmsNew => constants::LMS_NEW,
        }
    }
}

#[derive(Clone)]
pub(crate) struct Site {
    pub(crate) result: Result<()>,
    pub(crate) revision: u64,
    cooldown_until: Option<Instant>,
}

impl Site {
    pub(crate) fn cooling_down(&self) -> bool {
        self.cooldown_until
            .is_some_and(|until| until > Instant::now())
    }
}

pub(crate) struct Route {
    pub(crate) mode: AccessMode,
    pub(crate) transport: Transport,
    gateway: RwLock<Result<()>>,
    sites: RwLock<[Site; 2]>,
    flight: Mutex<()>,
}

impl Route {
    pub(crate) fn new(mode: AccessMode, transport: Transport) -> Self {
        Self {
            mode,
            transport,
            gateway: RwLock::new(Err(Error::NotLoggedIn)),
            sites: RwLock::new(std::array::from_fn(|_| Site {
                result: Err(Error::NotLoggedIn),
                revision: 0,
                cooldown_until: None,
            })),
            flight: Mutex::new(()),
        }
    }

    pub(crate) fn site(&self, service: Service) -> Site {
        self.sites.read().unwrap()[service as usize].clone()
    }

    pub(crate) fn gateway_status(&self) -> Result<()> {
        self.gateway.read().unwrap().clone()
    }

    /// Trust an imported snapshot without probing it. Used when the caller has
    /// already validated the same cookies elsewhere; the first request that
    /// hits an expired session still reports `NotLoggedIn` and renews normally.
    pub(crate) fn adopt(&self) {
        *self.gateway.write().unwrap() = Ok(());
        let mut sites = self.sites.write().unwrap();
        for site in sites.iter_mut() {
            site.result = Ok(());
            site.revision += 1;
            site.cooldown_until = None;
        }
    }

    pub(crate) fn can_login(&self) -> Result<()> {
        if self
            .sites
            .read()
            .unwrap()
            .iter()
            .any(|site| site.result.is_ok())
        {
            return Ok(());
        }
        self.gateway_status()
    }

    fn update(&self, service: Service, result: Result<()>) {
        let site = &mut self.sites.write().unwrap()[service as usize];
        site.revision += 1;
        site.result = result;
        site.cooldown_until = None;
    }

    pub(crate) fn set_reachable(&self, service: Service, revision: u64, reachable: bool) {
        let site = &mut self.sites.write().unwrap()[service as usize];
        if site.revision == revision {
            site.cooldown_until = (!reachable).then(|| Instant::now() + NETWORK_COOLDOWN);
        }
    }

    pub(crate) async fn prewarm(&self, credentials: Credentials<'_>) {
        let deadline = tokio::time::Instant::now() + PREWARM_TIMEOUT;
        let gateway = tokio::time::timeout(
            STEP_TIMEOUT,
            auth::gateway(&self.transport, self.mode, credentials),
        )
        .await
        .unwrap_or_else(|_| Err(Error::Network("校园登录超时".into())));
        *self.gateway.write().unwrap() = gateway.clone();

        // 同一路由的 CAS 流程共享 Cookie，依次完成。两条路由可并发预热。
        for service in Service::ALL {
            let mut site_credentials = credentials;
            if matches!(
                gateway,
                Err(Error::Login(_)
                    | Error::MfaRequired
                    | Error::CaptchaRequired
                    | Error::IdentityRequired)
            ) {
                site_credentials.password = None;
            }
            let step_deadline = deadline.min(tokio::time::Instant::now() + STEP_TIMEOUT);
            let result = tokio::time::timeout_at(
                step_deadline,
                auth::service(&self.transport, self.mode, service, site_credentials),
            )
            .await
            .unwrap_or_else(|_| Err(Error::Network("站点会话预热超时".into())));
            let result = match (&gateway, result) {
                (Err(error), Err(Error::MissingCredentials | Error::WebvpnExpired)) => {
                    Err(error.clone())
                }
                (_, result) => result,
            };
            self.update(service, result);
        }
    }

    /// 用已有的 Cookie 验证站点会话：只发一个轻量请求，不重放 CAS。
    /// 适合调用方已经持有有效快照、但没有保存密码的场景。
    pub(crate) async fn verify(&self, service: Service) -> Result<()> {
        let url = url::Url::parse(&format!("{}/api/profile", service.origin()))
            .map_err(|_| Error::UnsupportedRoute)?;
        let target = self.mode.resolve(&url)?;
        let response = match tokio::time::timeout(
            STEP_TIMEOUT,
            self.transport.send(reqwest::Method::GET, &target, self.mode, None),
        )
        .await
        {
            Ok(Ok(response)) => response,
            Ok(Err(error)) => {
                self.update(service, Err(error.clone()));
                return Err(error);
            }
            Err(_) => {
                let error = Error::Network("站点验证超时".into());
                self.update(service, Err(error.clone()));
                return Err(error);
            }
        };
        let result = match auth::check_session(&response, self.mode) {
            Err(error) => Err(error),
            Ok(()) => {
                let status = response.status();
                // 2xx 与 404 都说明请求通过了认证；401/403 才是会话失效。
                if status.is_success() || status == reqwest::StatusCode::NOT_FOUND {
                    Ok(())
                } else if matches!(status, reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN) {
                    Err(Error::NotLoggedIn)
                } else {
                    Err(Error::ServiceUnavailable(status.as_u16()))
                }
            }
        };
        self.update(service, result.clone());
        result
    }

    pub(crate) async fn renew(
        &self,
        service: Service,
        seen: u64,
        credentials: Credentials<'_>,
    ) -> Result<()> {
        let _guard = self.flight.lock().await;
        let current = self.site(service);
        if current.revision != seen {
            return current.result;
        }

        let result = tokio::time::timeout(PREWARM_TIMEOUT, async {
            let result = auth::service(&self.transport, self.mode, service, credentials).await;
            if !matches!(result, Err(Error::WebvpnExpired)) {
                return result;
            }
            let gateway = auth::gateway(&self.transport, self.mode, credentials).await;
            *self.gateway.write().unwrap() = gateway.clone();
            gateway?;
            auth::service(&self.transport, self.mode, service, credentials).await
        })
        .await
        .unwrap_or_else(|_| Err(Error::Network("站点会话续期超时".into())));
        self.update(service, result.clone());
        result
    }
}

#[cfg(test)]
impl Route {
    pub(crate) fn set_status(&self, service: Service, result: Result<()>) {
        self.update(service, result);
    }
}
