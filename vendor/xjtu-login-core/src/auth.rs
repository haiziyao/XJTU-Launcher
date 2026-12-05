//! 校园 CAS 认证与站点会话验证。

use crate::constants::{self, CAS, WEBVPN, YWTB};
use crate::error::{Error, Result};
use crate::session::Service;
use crate::transport::{
    AccessMode, Transport, check_status, limited_bytes, network_error, parse_url,
};
use crate::webvpn;
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Method, Response, header};
use rsa::{Pkcs1v15Encrypt, RsaPublicKey, pkcs1::DecodeRsaPublicKey, pkcs8::DecodePublicKey};
use scraper::{Html, Selector};
use serde_json::Value;
use std::sync::LazyLock;
use url::Url;
use zeroize::Zeroizing;

const PAGE_LIMIT: usize = 2 * 1024 * 1024;
const KEY_LIMIT: usize = 32 * 1024;

#[derive(Clone, Copy)]
pub(crate) struct Credentials<'a> {
    pub username: &'a str,
    pub password: Option<&'a str>,
    pub device_id: &'a str,
}

pub(crate) async fn gateway(
    transport: &Transport,
    mode: AccessMode,
    credentials: Credentials<'_>,
) -> Result<()> {
    let (service, origin, portal) = match mode {
        AccessMode::Direct => {
            let callback = format!(
                "{YWTB}/?path={}",
                urlencoding::encode(&format!("{YWTB}/main.html#/Index"))
            );
            (callback, YWTB, false)
        }
        AccessMode::Webvpn => {
            match verify_portal(transport).await {
                Ok(()) => return Ok(()),
                Err(Error::WebvpnExpired) => {}
                Err(error) => return Err(error),
            }
            (format!("{WEBVPN}/login?cas_login=true"), WEBVPN, true)
        }
    };
    let mut login = parse_url(&format!("{CAS}/cas/login"))?;
    login.query_pairs_mut().append_pair("service", &service);
    let response = login_from(transport, &login, AccessMode::Direct, portal, credentials).await?;
    check_status(response.status())?;
    let landing = webvpn::logical(response.url())?;
    if !constants::at_origin(&landing, origin) || login_path(&landing) {
        return Err(Error::NotLoggedIn);
    }
    if portal {
        return verify_portal(transport).await;
    }
    Ok(())
}

async fn verify_portal(transport: &Transport) -> Result<()> {
    let url = parse_url(&format!("{WEBVPN}{}", constants::WEBVPN_USER_INFO))?;
    let response = transport
        .campus_request(Method::GET, &url, AccessMode::Direct, true)?
        .send()
        .await
        .map_err(network_error)?;
    if response.status().is_redirection() || response.status() == reqwest::StatusCode::UNAUTHORIZED
    {
        return Err(Error::WebvpnExpired);
    }
    check_status(response.status())?;
    let data: Value = serde_json::from_slice(&limited_bytes(response, KEY_LIMIT).await?)
        .map_err(|_| Error::Unexpected("WebVPN 用户信息未返回 JSON".into()))?;
    if response_data(&data)
        .get("username")
        .and_then(Value::as_str)
        .is_some_and(|username| !username.is_empty())
    {
        return Ok(());
    }
    Err(Error::Unexpected("WebVPN 用户信息缺少账号字段".into()))
}

pub(crate) async fn service(
    transport: &Transport,
    mode: AccessMode,
    service: Service,
    credentials: Credentials<'_>,
) -> Result<()> {
    match verify(transport, mode, service).await {
        Ok(()) => return Ok(()),
        Err(Error::NotLoggedIn) => {}
        Err(error) => return Err(error),
    }
    let landing = login_from(
        transport,
        &parse_url(service.origin())?,
        mode,
        mode == AccessMode::Webvpn,
        credentials,
    )
    .await?;
    check_status(landing.status())?;
    verify(transport, mode, service).await
}

async fn verify(transport: &Transport, mode: AccessMode, service: Service) -> Result<()> {
    let probe = parse_url(&format!("{}{}", service.origin(), constants::LMS_PROFILE))?;
    let response = transport.send(Method::GET, &probe, mode, None).await?;
    check_session(&response, mode)?;
    check_status(response.status())?;
    let destination = webvpn::logical(response.url())?;
    if !constants::at_origin(&destination, service.origin()) {
        return Err(Error::NotLoggedIn);
    }
    let data: Value = serde_json::from_slice(&limited_bytes(response, PAGE_LIMIT).await?)
        .map_err(|_| Error::Unexpected("会话验证未返回 JSON".into()))?;
    let valid = response_data(&data).get("id").is_some_and(|id| {
        id.as_u64().is_some() || id.as_str().is_some_and(|value| !value.is_empty())
    });
    if !valid {
        return Err(Error::Unexpected("会话验证响应缺少所需字段".into()));
    }
    Ok(())
}

pub(crate) fn check_session(response: &Response, mode: AccessMode) -> Result<()> {
    let url = webvpn::logical(response.url())?;
    if mode == AccessMode::Webvpn && constants::at_origin(&url, WEBVPN) {
        return Err(Error::WebvpnExpired);
    }
    if constants::at_origin(&url, CAS) || login_path(&url) {
        return Err(Error::NotLoggedIn);
    }
    Ok(())
}

fn login_path(url: &Url) -> bool {
    let path = url.path();
    path == "/login" || path.starts_with("/login/") || path == "/cas/login"
}

pub(crate) async fn login_from(
    transport: &Transport,
    entry: &Url,
    mode: AccessMode,
    portal: bool,
    credentials: Credentials<'_>,
) -> Result<Response> {
    let response = transport
        .campus_request(Method::GET, entry, mode, portal)?
        .send()
        .await
        .map_err(network_error)?;
    let response = transport.follow(response, mode, true, portal, true).await?;
    check_status(response.status())?;
    let url = webvpn::logical(response.url())?;
    if !constants::at_origin(&url, CAS) {
        if mode == AccessMode::Webvpn && constants::at_origin(&url, WEBVPN) {
            return Err(Error::WebvpnExpired);
        }
        return Ok(response);
    }

    let form = read_form(response).await?;
    let password = credentials
        .password
        .filter(|value| !value.is_empty())
        .filter(|_| !credentials.username.trim().is_empty())
        .ok_or(Error::MissingCredentials)?;
    if password.len() > 512 {
        return Err(Error::Login("校园密码长度无效".into()));
    }
    let public_key = transport
        .campus_request(
            Method::GET,
            &parse_url(&format!("{CAS}/cas/jwt/publicKey"))?,
            mode,
            portal,
        )?
        .send()
        .await
        .map_err(network_error)?;
    check_status(public_key.status())?;
    let key = limited_bytes(public_key, KEY_LIMIT).await?;
    let encrypted = Zeroizing::new(encrypt_password(password, &key)?);
    let mfa_state = if form.mfa {
        detect_mfa(transport, mode, portal, &url, credentials, &encrypted).await?
    } else {
        String::new()
    };
    let response = transport
        .campus_request(Method::POST, &url, mode, portal)?
        .form(&[
            ("username", credentials.username),
            ("password", encrypted.as_str()),
            ("execution", &form.execution),
            ("_eventId", "submit"),
            ("submit1", "Login1"),
            ("fpVisitorId", credentials.device_id),
            ("currentMenu", "1"),
            ("failN", "0"),
            ("captcha", ""),
            ("mfaState", &mfa_state),
            ("geolocation", ""),
            ("trustAgent", ""),
        ])
        .send()
        .await
        .map_err(network_error)?;
    let response = transport
        .follow(response, mode, true, portal, false)
        .await?;
    let destination = webvpn::logical(response.url())?;
    if mode == AccessMode::Webvpn && constants::at_origin(&destination, WEBVPN) {
        return Err(Error::WebvpnExpired);
    }
    if constants::at_origin(&destination, CAS) {
        let html = limited_bytes(response, PAGE_LIMIT).await?;
        return Err(cas_rejection(&String::from_utf8_lossy(&html)));
    }
    Ok(response)
}

struct Form {
    execution: String,
    mfa: bool,
}

async fn read_form(response: Response) -> Result<Form> {
    let html = limited_bytes(response, PAGE_LIMIT).await?;
    parse_form(&String::from_utf8_lossy(&html))
}

fn parse_form(text: &str) -> Result<Form> {
    static INPUT: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse("input[name=execution]").unwrap());
    static CONFIG: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(
            r#"globalConfig\s*=\s*eval\('\('\s*\+\s*("(?:\\.|[^"\\])*")\s*\+\s*'\)'\s*\)"#,
        )
        .unwrap()
    });
    let execution = Html::parse_document(text)
        .select(&INPUT)
        .next()
        .and_then(|input| input.value().attr("value"))
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Error::Unexpected("未找到校园登录表单".into()))?
        .to_owned();
    let config = CONFIG
        .captures(text)
        .and_then(|captures| serde_json::from_str::<String>(&captures[1]).ok())
        .and_then(|value| serde_json::from_str::<Value>(&value).ok());
    let mfa = config
        .as_ref()
        .and_then(|value| value.get("mfaEnabled"))
        .is_none_or(|value| value != &Value::Bool(false) && value != "false");
    Ok(Form { execution, mfa })
}

fn cas_rejection(text: &str) -> Error {
    static IDENTITY: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse(".account-wrap").unwrap());
    static ALERT: LazyLock<Selector> =
        LazyLock::new(|| Selector::parse("el-alert[type=error]").unwrap());
    let html = Html::parse_document(text);
    if html.select(&IDENTITY).next().is_some() {
        return Error::IdentityRequired;
    }
    if html.select(&ALERT).any(|alert| {
        let title = alert.value().attr("title").unwrap_or_default();
        title.contains("密码") || alert.text().any(|text| text.contains("密码"))
    }) {
        return Error::Login("校园账号或密码未通过验证".into());
    }
    if html.select(&ALERT).any(|alert| {
        let title = alert.value().attr("title").unwrap_or_default();
        title.contains("验证码") || alert.text().any(|text| text.contains("验证码"))
    }) || html
        .select(&Selector::parse("img[src*=captcha]").unwrap())
        .next()
        .is_some()
    {
        return Error::CaptchaRequired;
    }
    Error::Login("校园认证未完成".into())
}

async fn detect_mfa(
    transport: &Transport,
    mode: AccessMode,
    portal: bool,
    page: &Url,
    credentials: Credentials<'_>,
    encrypted: &str,
) -> Result<String> {
    let url = parse_url(&format!("{CAS}/cas/mfa/detect"))?;
    let response = transport
        .campus_request(Method::POST, &url, mode, portal)?
        .header(header::REFERER, mode.resolve(page)?.as_str())
        .form(&[
            ("username", credentials.username),
            ("password", encrypted),
            ("fpVisitorId", credentials.device_id),
            ("loginType", "passwordLogin"),
        ])
        .send()
        .await
        .map_err(network_error)?;
    check_status(response.status())?;
    let payload: Value = serde_json::from_slice(&limited_bytes(response, KEY_LIMIT).await?)
        .map_err(|_| Error::Unexpected("无法解析校园二次验证状态".into()))?;
    mfa_state(&payload)
}

fn response_data(payload: &Value) -> &Value {
    payload
        .get("data")
        .filter(|value| value.is_object())
        .unwrap_or(payload)
}

fn mfa_state(payload: &Value) -> Result<String> {
    let data = response_data(payload);
    match data.get("need").and_then(Value::as_bool) {
        Some(false) => {}
        Some(true) => return Err(Error::MfaRequired),
        None => return Err(Error::Unexpected("校园二次验证响应缺少验证状态".into())),
    }
    data.get("state")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::Unexpected("校园二次验证响应缺少会话状态".into()))
}

fn encrypt_password(password: &str, pem: &[u8]) -> Result<String> {
    let invalid_key = || Error::Unexpected("校园认证公钥格式无效".into());
    let pem = std::str::from_utf8(pem).map_err(|_| invalid_key())?.trim();
    let public = if let Some(content) = pem
        .strip_prefix("-----BEGIN PUBLIC KEY-----")
        .and_then(|s| s.strip_suffix("-----END PUBLIC KEY-----"))
    {
        let der = STANDARD
            .decode(content.split_whitespace().collect::<String>())
            .map_err(|_| invalid_key())?;
        RsaPublicKey::from_public_key_der(&der).map_err(|_| invalid_key())?
    } else if let Some(content) = pem
        .strip_prefix("-----BEGIN RSA PUBLIC KEY-----")
        .and_then(|s| s.strip_suffix("-----END RSA PUBLIC KEY-----"))
    {
        let der = STANDARD
            .decode(content.split_whitespace().collect::<String>())
            .map_err(|_| invalid_key())?;
        RsaPublicKey::from_pkcs1_der(&der).map_err(|_| invalid_key())?
    } else {
        let der = STANDARD
            .decode(pem.split_whitespace().collect::<String>())
            .map_err(|_| invalid_key())?;
        RsaPublicKey::from_public_key_der(&der)
            .or_else(|_| RsaPublicKey::from_pkcs1_der(&der))
            .map_err(|_| invalid_key())?
    };
    let encrypted = public
        .encrypt(&mut rand::rngs::OsRng, Pkcs1v15Encrypt, password.as_bytes())
        .map_err(|_| Error::Login("校园密码加密失败".into()))?;
    Ok(format!("__RSA__{}", STANDARD.encode(encrypted)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsa::{RsaPrivateKey, pkcs8::EncodePublicKey};

    #[test]
    fn cas_password_uses_pkcs1_ciphertext_with_the_expected_prefix() {
        let private = RsaPrivateKey::new(&mut rand::rngs::OsRng, 1024).unwrap();
        let public = private.to_public_key().to_public_key_der().unwrap();
        let form_value = encrypt_password(
            "test-password",
            STANDARD.encode(public.as_bytes()).as_bytes(),
        )
        .unwrap();
        let encrypted = STANDARD
            .decode(form_value.strip_prefix("__RSA__").unwrap())
            .unwrap();
        assert_eq!(
            private.decrypt(Pkcs1v15Encrypt, &encrypted).unwrap(),
            b"test-password"
        );
    }

    #[test]
    fn cas_preserves_interaction_errors_without_returning_page_content() {
        assert!(matches!(
            cas_rejection("<div class='account-wrap'></div>"),
            Error::IdentityRequired
        ));
        assert!(matches!(
            cas_rejection("<el-alert type='error' title='验证码错误'></el-alert>"),
            Error::CaptchaRequired
        ));
        let error =
            cas_rejection("<el-alert type='error' title='密码错误: private-data'></el-alert>");
        assert!(matches!(error, Error::Login(_)));
        assert!(!error.to_string().contains("private-data"));
    }

    #[test]
    fn cas_mfa_accepts_wrapped_and_direct_responses() {
        for payload in [
            serde_json::json!({"code": 0, "data": {"state": "test-state", "need": false}}),
            serde_json::json!({"state": "test-state", "need": false}),
        ] {
            assert_eq!(mfa_state(&payload).unwrap(), "test-state");
        }
        assert!(matches!(
            mfa_state(&serde_json::json!({"data": {"need": true}})),
            Err(Error::MfaRequired)
        ));
    }

    #[test]
    fn cas_disabled_mfa_config_is_read_without_executing_javascript() {
        let html = r#"<input name="execution" value="e1s1">
            <script>globalConfig = eval('(' + "{\"mfaEnabled\":false}" + ')')</script>"#;
        let form = parse_form(html).unwrap();
        assert_eq!(form.execution, "e1s1");
        assert!(!form.mfa);
    }
}
