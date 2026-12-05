//! 通用请求器。业务 API 与自定义请求使用相同的选路规则。

use crate::auth;
use crate::context::{AccessMode, ContextLogin, Routing, Service};
use crate::error::{Error, Result};
use crate::session::Route;
use crate::transport::{check_status, network_error, safe_read};
use reqwest::{Client, Method};
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

#[derive(Clone, Copy)]
pub struct Requester<'a> {
    ctx: &'a ContextLogin,
    routing: Routing,
}

impl<'a> Requester<'a> {
    pub(crate) fn new(ctx: &'a ContextLogin, routing: Routing) -> Self {
        Self { ctx, routing }
    }

    pub(crate) fn context(&self) -> &'a ContextLogin {
        self.ctx
    }

    /// 获取固定路由的底层客户端。自动入口返回直连客户端。
    /// 调用方自行提供实际地址并处理响应；受控请求请使用本类型的其余方法。
    pub fn raw(&self) -> Result<&'a Client> {
        let mode = match self.routing {
            Routing::Auto => AccessMode::Direct,
            Routing::Only(mode) => mode,
        };
        Ok(self.ctx.route(mode)?.transport.client())
    }

    /// 一次解析地址和选定的客户端，供自行处理 HTTP 的调用方使用。
    pub fn raw_for(&self, url: &str) -> Result<(&'a Client, Url)> {
        let url = self.ctx.target(self.routing, url)?;
        let route = self.ctx.select_route(self.routing, &url)?;
        Ok((route.transport.client(), route.mode.resolve(&url)?))
    }

    /// 使用此入口的选路规则解析实际地址。
    pub fn resolve(&self, url: &str) -> Result<Url> {
        let url = self.ctx.target(self.routing, url)?;
        let route = match self.routing {
            Routing::Only(mode) => self.ctx.route(mode)?,
            Routing::Auto => self.ctx.select_route(self.routing, &url)?,
        };
        route.mode.resolve(&url)
    }

    pub async fn json<T: DeserializeOwned>(&self, url: &str) -> Result<T> {
        let bytes = self.send(Method::GET, url, None, true).await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Unexpected("响应不是合法 JSON".into()))
    }

    pub async fn value(&self, url: &str) -> Result<Value> {
        self.json(url).await
    }

    pub async fn text(&self, url: &str) -> Result<String> {
        let bytes = self.send(Method::GET, url, None, true).await?;
        Ok(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub async fn bytes(&self, url: &str) -> Result<Vec<u8>> {
        self.send(Method::GET, url, None, true).await
    }

    pub async fn send_json<B: serde::Serialize, T: DeserializeOwned>(
        &self,
        method: Method,
        url: &str,
        body: &B,
    ) -> Result<T> {
        let body = serde_json::to_vec(body)
            .map_err(|_| Error::Unexpected("无法编码 JSON 请求体".into()))?;
        let read_only = safe_read(&method);
        let bytes = self.send(method, url, Some(body), read_only).await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Unexpected("响应不是合法 JSON".into()))
    }

    /// 不带请求体的 DELETE。返回空体时给出 `Value::Null`。
    pub async fn delete(&self, url: &str) -> Result<Value> {
        let bytes = self.send(Method::DELETE, url, None, false).await?;
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::Unexpected("响应不是合法 JSON".into()))
    }

    /// 部分校园服务把查询接口定义为 POST，由适配器显式标识为只读。
    pub(crate) async fn post_read(&self, url: &str) -> Result<Value> {
        let bytes = self.send(Method::POST, url, None, true).await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Unexpected("响应不是合法 JSON".into()))
    }

    async fn send(
        &self,
        method: Method,
        url: &str,
        body: Option<Vec<u8>>,
        read_only: bool,
    ) -> Result<Vec<u8>> {
        let url = self.ctx.target(self.routing, url)?;
        let route = self.ctx.select_route(self.routing, &url)?;
        if !read_only {
            return send_on(route, method, &url, body).await;
        }

        let service = Service::for_url(&url);
        let result = self
            .read_on(route, service, &method, &url, body.clone())
            .await;
        let Err(error) = &result else {
            return result;
        };
        if self.routing != Routing::Auto || !error.route_unavailable() {
            return result;
        }
        let alternate = match route.mode {
            AccessMode::Direct => AccessMode::Webvpn,
            AccessMode::Webvpn => AccessMode::Direct,
        };
        let Ok(other) = self.ctx.select_route(Routing::Only(alternate), &url) else {
            return result;
        };
        if service.is_none() && other.gateway_status().is_err() {
            return result;
        }
        self.read_on(other, service, &method, &url, body).await
    }

    async fn read_on(
        &self,
        route: &Route,
        service: Option<Service>,
        method: &Method,
        url: &Url,
        body: Option<Vec<u8>>,
    ) -> Result<Vec<u8>> {
        let Some(service) = service else {
            return send_on(route, method.clone(), url, body).await;
        };
        let site = route.site(service);
        site.result?;
        let mut result = send_on(route, method.clone(), url, body.clone()).await;
        let mut revision = site.revision;
        if matches!(result, Err(Error::NotLoggedIn | Error::WebvpnExpired)) {
            route
                .renew(service, revision, self.ctx.credentials())
                .await?;
            revision = route.site(service).revision;
            result = send_on(route, method.clone(), url, body).await;
        }
        match &result {
            Ok(_) => route.set_reachable(service, revision, true),
            Err(error) if error.route_unavailable() => {
                route.set_reachable(service, revision, false)
            }
            Err(_) => {}
        }
        result
    }
}

async fn send_on(
    route: &Route,
    method: Method,
    url: &Url,
    body: Option<Vec<u8>>,
) -> Result<Vec<u8>> {
    let response = route.transport.send(method, url, route.mode, body).await?;
    auth::check_session(&response, route.mode)?;
    check_status(response.status())?;
    Ok(response.bytes().await.map_err(network_error)?.to_vec())
}
