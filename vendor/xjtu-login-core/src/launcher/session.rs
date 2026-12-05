//! Standalone session renewals for accounts owned by the application.

use super::{
    accounts::{Account, SiteSession},
    auth, network, school,
};
use crate::AccessMode;
use url::Url;

/// A campus service with its own saved session that may expire independently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    Main,
    Direct,
    Profile,
    Lms,
    Fitness,
    Venue,
    Library,
    Textbook,
    Coupon,
    Portal,
    Gste,
}

impl Service {
    pub fn key(self) -> &'static str {
        match self {
            Service::Main => "main",
            Service::Direct => "direct",
            Service::Profile => "profile",
            Service::Lms => "lms",
            Service::Fitness => "fitness",
            Service::Venue => "venue",
            Service::Library => "library",
            Service::Textbook => "textbook",
            Service::Coupon => "coupon",
            Service::Portal => "portal",
            Service::Gste => "gste",
        }
    }
}

/// Classify a read-path error as an expired or missing session for `service`.
///
/// Only the specific expiry/missing-session phrases are matched, so a network
/// failure or a changed response format never triggers a password login.
pub fn is_login_error(service: Service, error: &str) -> bool {
    match service {
        Service::Main => {
            error.contains("校园会话已失效")
                || error.contains("请假服务登录已失效")
                || error.contains("教务登录态已失效")
                || error.contains("教务返回了登录页")
                || error.contains("研究生系统登录态已失效")
                || error.contains("考勤系统拒绝了请求")
        }
        Service::Direct => {
            error.contains("校园卡登录态已失效")
                || error.contains("校园卡登录已失效")
                || error.contains("校园卡登录未返回访问令牌")
                || error.contains("请先完成校园卡登录")
                || error.contains("请先完成直连登录")
                || error.contains("直连登录已失效")
        }
        Service::Profile => {
            error.contains("学籍登录已失效") || error.contains("请先完成学籍档案登录")
        }
        Service::Lms => error == school::lms::LOGIN_EXPIRED || error == school::lms::LOGIN_REQUIRED,
        Service::Fitness => error == school::sports::IDLE || error.contains("体测登录态已失效"),
        Service::Venue => error.contains("场馆登录") || error.contains("请先完成场馆系统登录"),
        Service::Library => error.contains("图书馆登录"),
        Service::Textbook => error.contains("教材中心登录"),
        Service::Coupon => {
            error == school::coupon::LOGIN_REQUIRED || error == school::coupon::LOGIN_EXPIRED
        }
        Service::Portal => {
            error == school::inbox::IDLE
                || error.contains("门户登录态")
                || error.contains("请先完成一网通办")
        }
        Service::Gste => {
            error == school::gste::LOGIN_EXPIRED || error.contains("研究生评教登录已失效")
        }
    }
}

/// Unix seconds from a JWT `exp` claim, without verifying the signature.
pub fn jwt_exp(token: &str) -> Option<i64> {
    let payload = token.split('.').nth(1)?;
    use base64::Engine;
    let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(payload.trim_end_matches('='))
        .ok()?;
    let value: serde_json::Value = serde_json::from_slice(&bytes).ok()?;
    value.get("exp").and_then(serde_json::Value::as_i64)
}

/// Treats a token as stale shortly before its actual `exp` so a slow request
/// cannot cross the boundary mid-flight.
pub fn jwt_expired(token: &str) -> bool {
    const MARGIN_SECS: i64 = 120;
    let Some(exp) = jwt_exp(token) else {
        return false;
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0);
    exp.saturating_sub(MARGIN_SECS) <= now
}

/// Refresh exactly one service on the account's route. The caller owns the
/// account lock and decides when to persist the resulting snapshot.
pub async fn renew(account: &mut Account, service: Service, visitor: &str) -> Result<(), String> {
    match service {
        Service::Main => return renew_main(account, visitor).await,
        Service::Textbook | Service::Coupon => {
            let session = match textbook_or_coupon(account, service, visitor).await {
                Err(error)
                    if error.contains("重新登录")
                        || service == Service::Textbook && error.contains("会话同步") =>
                {
                    renew_main(account, visitor).await?;
                    textbook_or_coupon(account, service, visitor).await?
                }
                result => result?,
            };
            account.sites.insert(service.key().into(), session);
            return Ok(());
        }
        _ => {}
    }

    let password = account
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动续期")?;
    let (site, refreshed_portal) = match service {
        Service::Direct => {
            account.direct_cookies = Some(
                auth::direct_login(school::CARD_LOGIN, &account.username, &password.0, visitor)
                    .await?,
            );
            return Ok(());
        }
        Service::Profile => {
            let (cookies, token, system_type) =
                auth::hello_login(&account.username, &password.0, visitor).await?;
            (
                SiteSession {
                    cookies: Some(cookies),
                    token: Some(token),
                    system_type: Some(system_type),
                },
                None,
            )
        }
        Service::Fitness => (fitness(account, &password.0, visitor).await?, None),
        Service::Lms | Service::Library | Service::Portal | Service::Venue => {
            let target = match service {
                Service::Lms => school::LMS_LOGIN,
                Service::Library => school::LIBRARY_LOGIN,
                Service::Portal => auth::YWTB,
                Service::Venue => school::VENUE_LOGIN,
                _ => unreachable!(),
            };
            let (transport, page, portal) =
                service_landing(account, target, &password.0, visitor).await?;
            let site = match service {
                Service::Portal => SiteSession {
                    cookies: None,
                    token: Some(
                        school::inbox::token_from_ticket(&page.url)
                            .ok_or("一网通办登录未返回令牌")?,
                    ),
                    system_type: Some("ywtb".into()),
                },
                Service::Venue => venue(&transport, page, account.mode).await?,
                _ => cookie_session(transport.snapshot()?),
            };
            (site, portal)
        }
        Service::Gste => (
            cookie_session(school::gste::login(account, visitor).await?),
            None,
        ),
        Service::Main | Service::Textbook | Service::Coupon => unreachable!(),
    };
    if let Some(cookies) = refreshed_portal {
        account.cookies = cookies.clone();
        account.webvpn_cookies = Some(cookies);
    }
    account.sites.insert(service.key().into(), site);
    Ok(())
}

async fn renew_main(account: &mut Account, visitor: &str) -> Result<(), String> {
    let password = account
        .password
        .as_ref()
        .ok_or("此账号未保存密码，无法自动续期")?;
    let mut login =
        auth::Login::begin_for_mode(account.degree.clone(), visitor.into(), account.mode).await?;
    login
        .act(auth::Action::Credentials {
            username: account.username.clone(),
            password: password.0.clone(),
            remember_password: true,
            captcha: String::new(),
            trust_device: false,
        })
        .await?;
    for _ in 0..2 {
        let view = login.view();
        if login.completed.is_some() || view.phase != auth::Phase::Credentials || !view.can_continue
        {
            break;
        }
        login
            .act(auth::Action::Continue {
                captcha: String::new(),
            })
            .await?;
    }
    let mut renewed = login.completed.take().ok_or("校园会话需要手动重新登录")?;
    if account
        .student_id
        .as_ref()
        .zip(renewed.student_id.as_ref())
        .is_some_and(|(old, new)| old != new)
    {
        return Err("续期返回了不同的校园身份".into());
    }
    renewed.id.clone_from(&account.id);
    renewed.avatar.clone_from(&account.avatar);
    renewed.sites = std::mem::take(&mut account.sites);
    renewed.direct_cookies = account.direct_cookies.take();
    if renewed.webvpn_cookies.is_none() {
        renewed.webvpn_cookies = account.webvpn_cookies.take();
    }
    if renewed.password.is_none() {
        renewed.password = account.password.take();
    }
    *account = renewed;
    Ok(())
}

async fn textbook_or_coupon(
    account: &Account,
    service: Service,
    visitor: &str,
) -> Result<SiteSession, String> {
    match service {
        Service::Textbook => school::textbook::login(account, visitor).await,
        Service::Coupon => school::coupon::login(account, visitor).await,
        _ => unreachable!(),
    }
}

async fn service_landing(
    account: &Account,
    target: &str,
    password: &str,
    visitor: &str,
) -> Result<(network::Transport, network::Page, Option<String>), String> {
    let seed = (account.mode == AccessMode::Webvpn).then_some(account.cookies.as_str());
    let first = auth::service_login_landing(
        target,
        account.mode,
        seed,
        &account.username,
        password,
        visitor,
    )
    .await;
    match first {
        Err(error) if error == auth::PORTAL_EXPIRED && account.mode == AccessMode::Webvpn => {}
        result => {
            let (transport, page) = result?;
            return Ok((transport, page, None));
        }
    }
    let portal = auth::portal_login(&account.username, password, visitor).await?;
    let (transport, page) = auth::service_login_landing(
        target,
        account.mode,
        Some(&portal),
        &account.username,
        password,
        visitor,
    )
    .await?;
    Ok((transport, page, Some(portal)))
}

fn cookie_session(cookies: String) -> SiteSession {
    SiteSession {
        cookies: Some(cookies),
        token: None,
        system_type: None,
    }
}

async fn fitness(account: &Account, password: &str, visitor: &str) -> Result<SiteSession, String> {
    let (transport, page) =
        auth::direct_login_landing(school::FITNESS_LOGIN, &account.username, password, visitor)
            .await?;
    let launch = match school::sports::Launch::parse(&page.url) {
        Ok(launch) => launch,
        Err(_) => {
            let service = Url::parse(school::FITNESS_LOGIN).map_err(|_| "体测登录地址无效")?;
            let reopened = transport
                .page(&service, AccessMode::Direct, &account.degree)
                .await?;
            school::sports::Launch::parse(&reopened.url)?
        }
    };
    school::sports::check_login(&transport.client, &launch).await?;
    Ok(SiteSession {
        cookies: Some(transport.snapshot()?),
        token: Some(launch.encode()),
        system_type: None,
    })
}

async fn venue(
    transport: &network::Transport,
    page: network::Page,
    mode: AccessMode,
) -> Result<SiteSession, String> {
    let entry = Url::parse(school::VENUE_LOGIN).map_err(|_| "场馆登录地址无效")?;
    let home = Url::parse(school::VENUE_HOME).map_err(|_| "场馆首页地址无效")?;
    if page.url.host_str() != home.host_str() {
        transport.page(&entry, mode, "undergraduate").await?;
    }
    let landing = transport.page(&home, mode, "undergraduate").await?;
    if landing.url.origin() != home.origin() || !school::venue_index_logged_in(&landing.html) {
        return Err("场馆系统未完成登录".into());
    }
    Ok(cookie_session(transport.snapshot()?))
}

/// The result of preparing one of the services available to the account.
pub struct ServiceStatus {
    pub service: Service,
    pub result: Result<(), String>,
}

/// Prepare the Launcher services for a signed-in account. The caller can
/// invoke this for its separately signed-in direct and WebVPN accounts.
pub async fn prewarm(account: &mut Account, visitor: &str) -> Vec<ServiceStatus> {
    use std::{sync::Arc, time::Duration};
    use tokio::{
        sync::Semaphore,
        task::JoinSet,
        time::{Instant, timeout_at},
    };

    let services: &[Service] = match account.degree.as_str() {
        "undergraduate" => &[
            Service::Direct,
            Service::Lms,
            Service::Library,
            Service::Profile,
            Service::Fitness,
            Service::Venue,
            Service::Portal,
            Service::Textbook,
            Service::Coupon,
        ],
        "postgraduate" => &[
            Service::Gste,
            Service::Lms,
            Service::Library,
            Service::Portal,
        ],
        _ => &[],
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let limit = Arc::new(Semaphore::new(3));
    let mut work = JoinSet::new();
    let mut results = Vec::with_capacity(services.len());

    for (index, &service) in services.iter().enumerate() {
        let mut snapshot = account.clone();
        let visitor = visitor.to_owned();
        let limit = limit.clone();
        work.spawn(async move {
            let _slot = limit.acquire().await.expect("prewarm semaphore is open");
            let until = deadline.min(Instant::now() + Duration::from_secs(12));
            let result = timeout_at(until, renew(&mut snapshot, service, &visitor))
                .await
                .unwrap_or_else(|_| Err("站点会话预热超时".into()));
            (index, snapshot, result)
        });
        results.push(ServiceStatus {
            service,
            result: Err("站点会话预热未在总时限内完成".into()),
        });
    }

    let initial_portal = account.cookies.clone();
    while let Ok(Some(joined)) = timeout_at(deadline, work.join_next()).await {
        let Ok((index, mut snapshot, result)) = joined else {
            continue;
        };
        let status = &mut results[index];
        if result.is_ok() {
            if status.service == Service::Direct {
                account.direct_cookies = snapshot.direct_cookies.take();
            } else if let Some(site) = snapshot.sites.remove(status.service.key()) {
                account.sites.insert(status.service.key().into(), site);
            }
            // Each site has its own snapshot. Only replace the shared portal
            // jar once, and only when the main business token stayed valid.
            if account.mode == AccessMode::Webvpn
                && account.cookies == initial_portal
                && snapshot.cookies != initial_portal
                && snapshot.token == account.token
            {
                account.cookies = snapshot.cookies;
                account.webvpn_cookies = snapshot.webvpn_cookies;
            }
        }
        status.result = result;
    }
    results
}
