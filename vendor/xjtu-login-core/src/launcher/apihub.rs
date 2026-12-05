//! The shared network entry point for Launcher community and Team Work calls.

use super::{
    accounts::{Account, SiteSession},
    session,
};
use crate::{AccessMode, Error, Result, constants};
use reqwest::{Client, Method, RequestBuilder, StatusCode, header, redirect};
use reqwest_cookie_store::CookieStoreMutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_JSON: usize = 4 * 1024 * 1024;

#[derive(Clone, Default, Deserialize, Serialize)]
pub struct Entrypoints {
    #[serde(default)]
    pub campus: Option<CampusEndpoint>,
    #[serde(default)]
    pub webvpn: Option<WebvpnEndpoint>,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct CampusEndpoint {
    pub host: String,
    pub port: u16,
    pub address: IpAddr,
}

#[derive(Clone, Deserialize, Serialize)]
pub struct WebvpnEndpoint {
    pub base: String,
}

impl Entrypoints {
    /// The caller can cache this public configuration alongside its settings.
    pub async fn fetch() -> Result<Self> {
        let client = builder()
            .timeout(Duration::from_secs(3))
            .build()
            .map_err(crate::transport::network_error)?;
        let response = client
            .get(format!("{}/entrypoints.json", constants::APIHUB))
            .send()
            .await
            .map_err(crate::transport::network_error)?;
        crate::transport::check_status(response.status())?;
        let bytes = crate::transport::limited_bytes(response, 64 * 1024).await?;
        serde_json::from_slice(&bytes)
            .map_err(|_| Error::Unexpected("ApiHub 入口配置格式无效".into()))
    }
}

struct Endpoint {
    base: Url,
    client: Client,
}

pub struct ApiHub {
    endpoints: Vec<Endpoint>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CallKind {
    Read,
    /// An authentication or lookup request that requires a real JSON reply.
    /// Connection failures may fall through, while timeouts retain the error.
    Probe,
    Write,
}

impl ApiHub {
    /// Build the entry chain in campus, WebVPN, cloud order. The caller can
    /// disable the VPN branch even when its account has a saved portal session.
    pub fn new(
        config: &Entrypoints,
        account: Option<&Account>,
        allow_webvpn: bool,
    ) -> Result<Self> {
        let mut endpoints = Vec::with_capacity(3);
        if let Some(campus) = &config.campus {
            let host = campus.host.trim().to_ascii_lowercase();
            if let Some(base) = Url::parse(&format!("https://{}:{}/", host, campus.port))
                .ok()
                .filter(|url| campus.port != 0 && url.host_str() == Some(host.as_str()))
                .filter(|url| url.username().is_empty() && url.password().is_none())
                .filter(|url| host.ends_with(".xjtu-launcher.cn") && url.path() == "/")
            {
                let client = builder()
                    .resolve(&host, SocketAddr::new(campus.address, campus.port))
                    .build()
                    .map_err(crate::transport::network_error)?;
                endpoints.push(Endpoint { base, client });
            }
        }

        if allow_webvpn && let (Some(config), Some(account)) = (&config.webvpn, account) {
            let snapshot = if account.mode == AccessMode::Webvpn {
                Some(account.cookies.as_str())
                    .filter(|cookies| !cookies.trim().is_empty())
                    .or(account.webvpn_cookies.as_deref())
            } else {
                account.webvpn_cookies.as_deref()
            };
            if let Some(base) = valid_vpn_base(&config.base)
                && let Some(store) =
                    snapshot.and_then(|json| cookie_store::serde::json::load(json.as_bytes()).ok())
            {
                let client = builder()
                    .cookie_provider(Arc::new(CookieStoreMutex::new(store)))
                    .build()
                    .map_err(crate::transport::network_error)?;
                endpoints.push(Endpoint { base, client });
            }
        }

        let base = crate::transport::parse_url(constants::APIHUB)?;
        let client = builder().build().map_err(crate::transport::network_error)?;
        endpoints.push(Endpoint { base, client });
        Ok(Self { endpoints })
    }

    /// The same entry point handles community, forum, Team Work and other
    /// ApiHub JSON calls. Query strings, JSON and multipart bodies can be added
    /// by configuring the request builder.
    pub async fn json(
        &self,
        kind: CallKind,
        method: Method,
        path: &str,
        token: Option<&str>,
        configure: impl Fn(RequestBuilder) -> RequestBuilder,
    ) -> Result<(StatusCode, Value)> {
        for endpoint in &self.endpoints {
            let target = endpoint_url(&endpoint.base, path)?;
            let mut request = endpoint
                .client
                .request(method.clone(), target)
                .header(header::ACCEPT, "application/json");
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            let response = match configure(request).send().await {
                Ok(response) => response,
                Err(error)
                    if error.is_connect() || kind == CallKind::Read && error.is_timeout() =>
                {
                    continue;
                }
                Err(error) => return Err(crate::transport::network_error(error)),
            };
            let status = response.status();
            if kind != CallKind::Write && status.is_server_error() {
                continue;
            }
            let bytes = crate::transport::limited_bytes(response, MAX_JSON).await?;
            let value = serde_json::from_slice::<Value>(&bytes)
                .ok()
                .filter(|value| value.is_object() || value.is_array());
            if status.is_client_error() || kind == CallKind::Write {
                return Ok((status, value.unwrap_or(Value::Null)));
            }
            if status.is_success()
                && let Some(value) = value
            {
                return Ok((status, value));
            }
        }
        Err(Error::Network("ApiHub 的可用入口未返回数据".into()))
    }

    /// Download an asset from any ready entry, with the caller's byte limit.
    pub async fn bytes(&self, path: &str, token: Option<&str>, limit: usize) -> Result<Vec<u8>> {
        for endpoint in &self.endpoints {
            let target = endpoint_url(&endpoint.base, path)?;
            let mut request = endpoint.client.get(target);
            if let Some(token) = token {
                request = request.bearer_auth(token);
            }
            let response = match request.send().await {
                Ok(response) => response,
                Err(error) if error.is_connect() || error.is_timeout() => continue,
                Err(error) => return Err(crate::transport::network_error(error)),
            };
            if response.status().is_server_error() || response.status().is_redirection() {
                continue;
            }
            crate::transport::check_status(response.status())?;
            return crate::transport::limited_bytes(response, limit).await;
        }
        Err(Error::Network("ApiHub 资源下载失败".into()))
    }

    pub async fn sign_in(
        &self,
        account: &mut Account,
        device_id: &str,
        privacy_accepted: Option<bool>,
    ) -> Result<SignIn> {
        let mut credentials = profile_credential(account, device_id).await?;
        for attempt in 0..=1 {
            let mut payload =
                json!({"studentNo": credentials.student_no, "campusCredential": credentials.token});
            if let Some(accepted) = privacy_accepted {
                payload["privacyAccepted"] = Value::Bool(accepted);
            }
            let (status, body) = self
                .json(
                    CallKind::Probe,
                    Method::POST,
                    "api/auth/login",
                    None,
                    |request| request.json(&payload),
                )
                .await?;
            match status {
                StatusCode::OK | StatusCode::CREATED => {
                    let token = body
                        .get("data")
                        .and_then(|body| body.get("accessToken"))
                        .and_then(Value::as_str)
                        .filter(|token| !token.trim().is_empty())
                        .ok_or_else(|| Error::Unexpected("社区登录未返回令牌".into()))?;
                    account.sites.insert(
                        "community".into(),
                        SiteSession {
                            token: Some(token.into()),
                            ..SiteSession::default()
                        },
                    );
                    return Ok(SignIn::SignedIn);
                }
                StatusCode::NOT_FOUND => return Ok(SignIn::NeedsRegistration),
                StatusCode::PRECONDITION_REQUIRED => return Ok(SignIn::NeedsPrivacyConsent),
                StatusCode::UNAUTHORIZED if attempt == 0 => {
                    session::renew(account, session::Service::Profile, device_id)
                        .await
                        .map_err(Error::Login)?;
                    credentials = profile_credential(account, device_id).await?;
                }
                _ => {
                    crate::transport::check_status(status)?;
                    return Err(Error::Unexpected("社区登录响应无效".into()));
                }
            }
        }
        Err(Error::NotLoggedIn)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignIn {
    SignedIn,
    NeedsRegistration,
    NeedsPrivacyConsent,
}

pub struct ProfileCredential {
    pub student_no: String,
    pub token: String,
}

pub async fn profile_credential(
    account: &mut Account,
    device_id: &str,
) -> Result<ProfileCredential> {
    fn token(account: &Account) -> Option<&str> {
        account
            .sites
            .get("profile")
            .and_then(|site| site.token.as_deref())
            .filter(|token| !token.trim().is_empty() && !session::jwt_expired(token))
    }
    if token(account).is_none() {
        session::renew(account, session::Service::Profile, device_id)
            .await
            .map_err(Error::Login)?;
    }
    let token = token(account).ok_or(Error::NotLoggedIn)?.to_owned();
    let student_no = account
        .student_id
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| Error::Login("校园账号缺少学号".into()))?
        .to_owned();
    Ok(ProfileCredential { student_no, token })
}

fn builder() -> reqwest::ClientBuilder {
    Client::builder()
        .timeout(TIMEOUT)
        .connect_timeout(Duration::from_secs(2))
        .redirect(redirect::Policy::none())
        .user_agent(super::network::USER_AGENT)
}

fn valid_vpn_base(base: &str) -> Option<Url> {
    let mut url = crate::transport::parse_url(base.trim()).ok()?;
    if !constants::at_origin(&url, constants::WEBVPN)
        || url.query().is_some()
        || url.fragment().is_some()
    {
        return None;
    }
    let mut segments = url.path_segments()?;
    let scheme = segments.next()?;
    if !(scheme == "http" || scheme == "https" || scheme.starts_with("http-"))
        || segments.next().is_none_or(|segment| {
            segment.len() < 32 || !segment.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    {
        return None;
    }
    if !url.path().ends_with('/') {
        url.path_segments_mut().ok()?.push("");
    }
    Some(url)
}

fn endpoint_url(base: &Url, path: &str) -> Result<Url> {
    let mut target = base.clone();
    let path = path.trim_start_matches('/');
    if !path.starts_with("api/") {
        return Err(Error::Url("ApiHub 请求路径必须位于 /api/".into()));
    }
    let mut segments = target
        .path_segments_mut()
        .map_err(|_| Error::UnsupportedRoute)?;
    segments.pop_if_empty();
    for segment in path.split('/') {
        if segment.is_empty() || matches!(segment, "." | "..") {
            return Err(Error::Url("ApiHub 请求路径无效".into()));
        }
        segments.push(segment);
    }
    drop(segments);
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_path_is_bound_to_its_prefix() {
        let base = Url::parse("https://webvpn.xjtu.edu.cn/http-8080/prefix/").unwrap();
        assert_eq!(
            endpoint_url(&base, "/api/team/orgs").unwrap().path(),
            "/http-8080/prefix/api/team/orgs"
        );
        for path in ["https://example.com/api/", "api/../admin", "api//team"] {
            assert!(endpoint_url(&base, path).is_err());
        }
    }

    #[test]
    fn endpoint_chain_does_not_accept_a_foreign_vpn_origin() {
        assert!(
            valid_vpn_base("https://example.com/https/77726476706e69737468656265737421/").is_none()
        );
        assert!(
            valid_vpn_base("https://webvpn.xjtu.edu.cn/https/77726476706e69737468656265737421/")
                .is_some()
        );
    }
}
