//! 学校 WebVPN 网关使用的路由格式。

use crate::constants::{self, WEBVPN, WEBVPN_KEY};
use crate::error::{Error, Result};
use aes::cipher::{AsyncStreamCipher, KeyIvInit};
use url::Url;

pub(crate) fn supports(url: &Url) -> bool {
    constants::campus_origin(url) && !constants::at_origin(url, constants::CARD)
}

pub(crate) fn encode(url: &Url) -> Result<Url> {
    if !supports(url) {
        return Err(Error::UnsupportedRoute);
    }
    encode_known(url)
}

/// Shared by callers that have already checked their own destination policy.
pub(crate) fn encode_known(url: &Url) -> Result<Url> {
    if !url.username().is_empty() || url.password().is_some() {
        return Err(Error::UnsupportedRoute);
    }
    if constants::at_origin(url, WEBVPN) {
        return Ok(url.clone());
    }

    let segment = match url.scheme() {
        "https" => "https".to_owned(),
        "http" => format!(
            "http-{}",
            url.port_or_known_default().ok_or(Error::UnsupportedRoute)?
        ),
        _ => return Err(Error::UnsupportedRoute),
    };
    let mut host = url
        .host_str()
        .ok_or(Error::UnsupportedRoute)?
        .as_bytes()
        .to_vec();
    cfb_mode::Encryptor::<aes::Aes128>::new(WEBVPN_KEY.into(), WEBVPN_KEY.into())
        .encrypt(&mut host);
    let mut vpn = Url::parse(&format!(
        "{WEBVPN}/{segment}/{}{}{}",
        hex::encode(WEBVPN_KEY),
        hex::encode(host),
        url.path()
    ))
    .map_err(|_| Error::UnsupportedRoute)?;
    vpn.set_query(url.query());
    vpn.set_fragment(url.fragment());
    Ok(vpn)
}

pub(crate) fn logical(url: &Url) -> Result<Url> {
    let decoded = decode(url)?;
    if &decoded != url && !supports(&decoded) {
        return Err(Error::UnsupportedRoute);
    }
    Ok(decoded)
}

/// Decode the wire format. Callers apply the destination policy.
pub(crate) fn decode(url: &Url) -> Result<Url> {
    if !constants::at_origin(url, WEBVPN) {
        return Ok(url.clone());
    }
    let Some((segment, path)) = url.path().trim_start_matches('/').split_once('/') else {
        return Ok(url.clone());
    };
    let (scheme, port) = match segment {
        "https" | "http" => (segment, None),
        _ => match segment.strip_prefix("http-") {
            Some(port) => (
                "http",
                Some(port.parse::<u16>().map_err(|_| Error::UnsupportedRoute)?),
            ),
            None => return Ok(url.clone()),
        },
    };
    let (encoded, path) = path.split_once('/').unwrap_or((path, ""));
    let suffix = encoded
        .strip_prefix(&hex::encode(WEBVPN_KEY))
        .ok_or(Error::UnsupportedRoute)?;
    let mut host = hex::decode(suffix).map_err(|_| Error::UnsupportedRoute)?;
    cfb_mode::Decryptor::<aes::Aes128>::new(WEBVPN_KEY.into(), WEBVPN_KEY.into())
        .decrypt(&mut host);
    let host = std::str::from_utf8(&host).map_err(|_| Error::UnsupportedRoute)?;
    let mut logical =
        Url::parse(&format!("{scheme}://{host}/{path}")).map_err(|_| Error::UnsupportedRoute)?;
    if logical.host_str() != Some(host) {
        return Err(Error::UnsupportedRoute);
    }
    if let Some(port) = port {
        logical
            .set_port(Some(port))
            .map_err(|_| Error::UnsupportedRoute)?;
    }
    if constants::webvpn_host(&logical) {
        return Err(Error::UnsupportedRoute);
    }
    logical.set_query(url.query());
    logical.set_fragment(url.fragment());
    Ok(logical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_launcher_https_encoding_and_preserves_url_parts() {
        let original =
            Url::parse(&format!("{}/api/profile?term=1#profile", constants::LMS)).unwrap();
        let mapped = encode(&original).unwrap();
        assert_eq!(
            mapped.as_str(),
            format!(
                "{WEBVPN}/https/77726476706e69737468656265737421fcfa52d23f3a7c45300d8db9d6562d/api/profile?term=1#profile"
            )
        );
        assert_eq!(logical(&mapped).unwrap(), original);
    }

    #[test]
    fn preserves_a_known_http_service_port() {
        let original = Url::parse(constants::LIBRARY_SEAT).unwrap();
        let mapped = encode(&original).unwrap();
        assert!(mapped.path().starts_with("/http-8086/"));
        assert_eq!(logical(&mapped).unwrap(), original);
    }

    #[test]
    fn rejects_unregistered_hosts_and_direct_only_services() {
        for origin in [
            constants::CARD,
            constants::APIHUB,
            "https://example.com",
            "https://lms.xjtu.edu.cn:444",
        ] {
            assert!(matches!(
                encode(&Url::parse(origin).unwrap()),
                Err(Error::UnsupportedRoute)
            ));
        }
    }
}
