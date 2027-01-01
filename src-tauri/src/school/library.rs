//! Library seat adapter. The seat system is plain HTTP on the campus network
//! and keeps its own CAS cookie session under `sites.library`; WebVPN reaches
//! it through the port-aware `http-8086` mapping.
#[cfg(test)]
use crate::network::{AccessMode, Transport};
use serde_json::{json, Value};
#[cfg(test)]
use url::Url;

#[cfg(test)]
const BASE: &str = "http://rg.lib.xjtu.edu.cn:8086";
pub(crate) const LOGIN_URL: &str = "http://rg.lib.xjtu.edu.cn:8086/seat/";

/// Floor codes are fixed by the school system; the UI picks from this list.
pub fn floors() -> Value {
    json!([
        {"campus": "兴庆", "code": "xingqing2floor", "name": "2 层"},
        {"campus": "兴庆", "code": "xingqing3floor", "name": "3 层"},
        {"campus": "兴庆", "code": "xingqing4floor", "name": "4 层"},
        {"campus": "创新港", "code": "inno1floor", "name": "1 层"},
        {"campus": "创新港", "code": "inno2floor", "name": "2 层"},
        {"campus": "雁塔", "code": "yanta1floor", "name": "1 层"},
        {"campus": "雁塔", "code": "yanta2floor", "name": "2 层"},
        {"campus": "雁塔", "code": "yanta3floor", "name": "3 层"},
        {"campus": "雁塔", "code": "yanta4floor", "name": "4 层"},
    ])
}

pub fn valid_floor(code: &str) -> bool {
    floors()
        .as_array()
        .is_some_and(|list| list.iter().any(|item| item["code"] == code))
}

pub fn valid_area(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= 64
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floors_and_area_codes_are_bounded() {
        assert!(valid_floor("xingqing2floor"));
        assert!(!valid_floor("xingqing9floor"));
        assert!(valid_area("A101"));
        assert!(!valid_area(""));
        assert!(!valid_area("A 101"));
        assert!(!valid_area("区域/../x"));
    }

    /// Manual probe: signs in with the saved account and reads one floor. It
    /// prints no cookies or password material.
    #[tokio::test]
    #[ignore = "live probe; reads the local account file and never prints secrets"]
    async fn live_library_login_probe() {
        let home = std::env::var("HOME").expect("home");
        let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
        crate::vault::initialize(directory.clone()).expect("credential store");
        let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
        let account = book.active().expect("active account");
        let Some(saved) = account.password.as_ref() else {
            println!("no saved password");
            return;
        };
        println!(
            "mode={:?} library_site={}",
            account.mode,
            account.sites.contains_key("library")
        );
        let seed = (account.mode == AccessMode::Webvpn).then_some(account.cookies.as_str());
        match crate::auth::service_login(
            LOGIN_URL,
            account.mode,
            seed,
            &account.username,
            &saved.0,
            "live-library-probe",
        )
        .await
        {
            Ok(cookies) => {
                println!("login ok, jar={} bytes", cookies.len());
                let transport = Transport::new(Some(&cookies)).expect("transport");
                let url =
                    Url::parse(&format!("{BASE}/qspace?lang=zh&floor=xingqing2floor")).unwrap();
                let address = Transport::address(&url, account.mode).unwrap();
                match transport
                    .client
                    .get(address)
                    .header("X-Requested-With", "XMLHttpRequest")
                    .send()
                    .await
                {
                    Ok(response) => {
                        println!("qspace status={}", response.status());
                        let text = response.text().await.unwrap_or_default();
                        println!(
                            "qspace len={} has_sp={}",
                            text.len(),
                            text.contains("\"sp\"")
                        );
                        let area = serde_json::from_str::<Value>(&text).ok().and_then(|value| {
                            value
                                .get("sp")
                                .and_then(Value::as_object)
                                .and_then(|areas| {
                                    areas.keys().find(|code| !code.is_empty()).cloned()
                                })
                        });
                        if let Some(area) = area {
                            let url = Url::parse_with_params(
                                &format!("{BASE}/qseat"),
                                [("sp", area.as_str())],
                            )
                            .unwrap();
                            let address = Transport::address(&url, account.mode).unwrap();
                            match transport
                                .client
                                .get(address)
                                .header("X-Requested-With", "XMLHttpRequest")
                                .send()
                                .await
                            {
                                Ok(response) => {
                                    let status = response.status();
                                    let text = response.text().await.unwrap_or_default();
                                    println!(
                                        "qseat area={area} status={status} len={} has_seat={}",
                                        text.len(),
                                        text.contains("\"seat\"")
                                    );
                                }
                                Err(error) => println!("qseat request error: {error}"),
                            }
                        }
                    }
                    Err(error) => println!("qspace request error: {error}"),
                }
            }
            Err(error) => println!("login error: {error}"),
        }
    }
}
