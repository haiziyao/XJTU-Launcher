//! HTTP 客户端、路由与跨站跳转限制。

use crate::constants::{self, WEBVPN};
use crate::error::{Error, Result};
use crate::webvpn;
use reqwest::{Client, Method, Response, StatusCode, header, redirect};
use reqwest_cookie_store::{CookieStore, CookieStoreMutex};
use std::{sync::Arc, time::Duration};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_REDIRECTS: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AccessMode {
    #[default]
    Direct,
    Webvpn,
}

impl AccessMode {
    pub(crate) fn resolve(self, url: &Url) -> Result<Url> {
        match self {
            Self::Direct => Ok(url.clone()),
            Self::Webvpn => webvpn::encode(url),
        }
    }
}

pub(crate) fn parse_url(url: &str) -> Result<Url> {
    let parsed = Url::parse(url).map_err(|error| Error::Url(error.to_string()))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.host_str().is_none()
    {
        return Err(Error::Url("需要不含凭据的 HTTP 或 HTTPS 地址".into()));
    }
    Ok(parsed)
}

pub(crate) struct Transport {
    guarded: Client,
    raw: Client,
    cookies: Arc<CookieStoreMutex>,
}

impl Transport {
    pub(crate) fn new() -> Self {
        Self::with_cookies(CookieStore::default())
    }

    pub(crate) fn from_snapshot(snapshot: &str) -> Result<Self> {
        let cookies = cookie_store::serde::json::load(snapshot.as_bytes())
            .map_err(|_| Error::SessionSnapshot)?;
        Ok(Self::with_cookies(cookies))
    }

    fn with_cookies(cookies: CookieStore) -> Self {
        let cookies = Arc::new(CookieStoreMutex::new(cookies));
        let builder = || {
            let mut builder = Client::builder()
                .use_rustls_tls()
                .cookie_provider(cookies.clone())
                .connect_timeout(Duration::from_secs(5))
                .http1_ignore_invalid_headers_in_responses(true)
                .user_agent(concat!("XJTU-Login-Core/", env!("CARGO_PKG_VERSION")));
            // Optional test/proxy override, e.g. a campus SOCKS gateway.
            if let Ok(proxy) = std::env::var("XJTU_HTTP_PROXY") {
                if let Ok(proxy) = reqwest::Proxy::all(&proxy) {
                    builder = builder.proxy(proxy);
                }
            }
            builder
        };
        let guarded = builder()
            .redirect(redirect::Policy::none())
            .retry(reqwest::retry::never())
            .build()
            .expect("构建 HTTP 客户端失败");
        let raw = builder().build().expect("构建 HTTP 客户端失败");
        Self {
            guarded,
            raw,
            cookies,
        }
    }

    pub(crate) fn snapshot(&self) -> Result<String> {
        let cookies = self.cookies.lock().map_err(|_| Error::SessionSnapshot)?;
        let mut bytes = Vec::new();
        cookie_store::serde::json::save_incl_expired_and_nonpersistent(&cookies, &mut bytes)
            .map_err(|_| Error::SessionSnapshot)?;
        String::from_utf8(bytes).map_err(|_| Error::SessionSnapshot)
    }

    pub(crate) fn cookie(&self, url: &Url, name: &str) -> Result<Option<String>> {
        let cookies = self.cookies.lock().map_err(|_| Error::SessionSnapshot)?;
        Ok(cookies
            .get_request_values(url)
            .find_map(|(key, value)| (key == name).then(|| value.to_owned())))
    }

    pub(crate) fn client(&self) -> &Client {
        &self.raw
    }

    pub(crate) fn campus_request(
        &self,
        method: Method,
        url: &Url,
        mode: AccessMode,
        portal: bool,
    ) -> Result<reqwest::RequestBuilder> {
        if !constants::campus_origin(url)
            || (constants::at_origin(url, WEBVPN) && !portal)
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err(Error::UnsupportedRoute);
        }
        Ok(self
            .guarded
            .request(method, mode.resolve(url)?)
            .timeout(TIMEOUT))
    }

    pub(crate) async fn follow(
        &self,
        mut response: Response,
        mode: AccessMode,
        campus: bool,
        portal: bool,
        mut read_only: bool,
    ) -> Result<Response> {
        for _ in 0..MAX_REDIRECTS {
            if !response.status().is_redirection() {
                return Ok(response);
            }
            if !read_only
                && matches!(
                    response.status(),
                    StatusCode::TEMPORARY_REDIRECT | StatusCode::PERMANENT_REDIRECT
                )
            {
                return Err(Error::Unexpected("跳转要求重复提交".into()));
            }
            if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
                return Ok(response);
            }
            let location = response
                .headers()
                .get(header::LOCATION)
                .and_then(|value| value.to_str().ok())
                .ok_or_else(|| Error::Unexpected("跳转缺少有效地址".into()))?;
            let actual = response
                .url()
                .join(location)
                .map_err(|_| Error::Url("跳转地址无效".into()))?;
            let next = parse_url(actual.as_str())?;
            let request = if campus {
                if constants::at_origin(&next, WEBVPN) && !portal {
                    return Err(Error::UnsupportedRoute);
                }
                let logical = webvpn::logical(&next)?;
                self.campus_request(Method::GET, &logical, mode, portal)?
            } else {
                self.public_request(Method::GET, &next)?
            };
            response = request.send().await.map_err(network_error)?;
            read_only = true;
        }
        Err(Error::Unexpected("跳转次数超出限制".into()))
    }

    fn public_request(&self, method: Method, url: &Url) -> Result<reqwest::RequestBuilder> {
        if constants::webvpn_host(url) {
            return Err(Error::UnsupportedRoute);
        }
        Ok(self.guarded.request(method, url.clone()).timeout(TIMEOUT))
    }

    pub(crate) async fn send(
        &self,
        method: Method,
        url: &Url,
        mode: AccessMode,
        json: Option<Vec<u8>>,
    ) -> Result<Response> {
        let campus = constants::campus_origin(url) || mode == AccessMode::Webvpn;
        let portal = mode == AccessMode::Webvpn;
        let read_only = safe_read(&method);
        let mut request = if campus {
            self.campus_request(method, url, mode, portal)?
        } else {
            self.public_request(method, url)?
        };
        request = request.header(header::ACCEPT, "application/json, text/plain, */*");
        if let Some(body) = json {
            request = request
                .header(header::CONTENT_TYPE, "application/json")
                .body(body);
        }
        let response = request.send().await.map_err(network_error)?;
        self.follow(response, mode, campus, portal, read_only).await
    }
}

pub(crate) fn safe_read(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD)
}

pub(crate) fn network_error(error: reqwest::Error) -> Error {
    if error.is_timeout() {
        Error::Network("请求超时".into())
    } else if error.is_connect() {
        Error::Network("连接失败".into())
    } else {
        Error::Network(error.without_url().to_string())
    }
}

pub(crate) fn check_status(status: StatusCode) -> Result<()> {
    match status.as_u16() {
        200..=299 => Ok(()),
        401 => Err(Error::NotLoggedIn),
        403 => Err(Error::PermissionDenied),
        502..=504 => Err(Error::ServiceUnavailable(status.as_u16())),
        _ => Err(Error::Unexpected(format!("HTTP {}", status.as_u16()))),
    }
}

pub(crate) async fn limited_bytes(mut response: Response, limit: usize) -> Result<Vec<u8>> {
    let size_error = || Error::Unexpected("响应超过大小限制".into());
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(size_error());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(network_error)? {
        if chunk.len() > limit - bytes.len() {
            return Err(size_error());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transport_distinguishes_expiration_permission_and_outages() {
        assert!(matches!(
            check_status(StatusCode::UNAUTHORIZED),
            Err(Error::NotLoggedIn)
        ));
        assert!(matches!(
            check_status(StatusCode::FORBIDDEN),
            Err(Error::PermissionDenied)
        ));
        assert!(
            check_status(StatusCode::SERVICE_UNAVAILABLE)
                .unwrap_err()
                .route_unavailable()
        );
        assert!(!Error::MfaRequired.route_unavailable());
    }

    #[test]
    fn generic_write_methods_never_qualify_for_a_read_retry() {
        for method in [Method::POST, Method::PATCH, Method::PUT, Method::DELETE] {
            assert!(!safe_read(&method));
        }
        assert!(safe_read(&Method::GET));
        assert!(safe_read(&Method::HEAD));
    }

    #[test]
    fn cookie_snapshot_round_trips_session_cookies() {
        use reqwest::cookie::CookieStore as _;

        let original = Transport::new();
        let url = parse_url(crate::constants::LMS).unwrap();
        original.cookies.set_cookies(
            &mut [&header::HeaderValue::from_static(
                "test-session=fixture; Secure; Path=/",
            )]
            .into_iter(),
            &url,
        );
        let restored = Transport::from_snapshot(&original.snapshot().unwrap()).unwrap();
        assert_eq!(
            restored.cookies.cookies(&url).unwrap(),
            "test-session=fixture"
        );
        assert!(Transport::new().cookies.cookies(&url).is_none());
    }
}
