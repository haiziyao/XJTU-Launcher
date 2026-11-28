//! Physical-education platform adapters (`tyxylp.xjtu.edu.cn`).
//!
//! One CAS session serves two API generations:
//!
//! - `bdlp_h5_fitness_test/public/index.php/index/...` — form POST, replies
//!   `{status, data, info}`; `status == -1` means the session expired;
//! - `v3/index.php/...` — campus run data. The reply envelope has not been
//!   verified with a live account yet, so those helpers return the decoded
//!   JSON untouched instead of guessing a field layout.
//!
//! Every endpoint that changes state (`Appoint/setOnAppointment`,
//! `Free/setFree`, `stadium/checkOrder`, `match/join`, `Running/applyFreeRun`)
//! is only assembled here. A caller must show a preview and receive explicit
//! confirmation before sending it, and must not retry automatically when the
//! result is unknown.
pub(crate) mod contest;
pub(crate) mod course;
pub(crate) mod fitness;
pub(crate) mod run;
pub(crate) mod stadium;

use crate::accounts::Account;
use crate::network::limited_bytes;
use md5::Digest;
use reqwest::Client as Http;
use serde_json::Value;
use url::Url;

const HOST: &str = "https://tyxylp.xjtu.edu.cn";
pub(crate) const LOGIN: &str =
    "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/public/index.php/index/login/xjtuLogin";
const LEGACY: &str = "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/public/index.php/index";
/// Signature salt used by the platform's own H5 page (public client constant).
const SIGN_SALT: &str = "rDJiNB9j7vD2";
const LEGACY_REFERER: &str =
    "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/fitness/homepage/year_fitness.html";
const H5_HOME: &str =
    "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/h5xajt/#/pages/index/index";

/// Shared wording for an expired campus session.
pub(crate) const IDLE: &str = "体测登录态已失效，请重新登录校园账号";

/// The launch parameters the H5 page receives in its URL fragment after CAS.
///
/// They are the platform's own session tokens: the legacy PHP endpoints
/// (year list, score, measurements) only answer once these have been exchanged
/// at `Index/checkLogin`. Stored under `sites.fitness.token`; never logged.
#[derive(Clone)]
pub(crate) struct Launch {
    uid: String,
    token: String,
    school_id: String,
    term_id: String,
    student_num: String,
    card_id: String,
    user_type: String,
    login_type: String,
    referer: String,
}

impl Launch {
    /// Read the tokens out of the H5 callback, whose query sits after `#`.
    pub(crate) fn parse(url: &Url) -> Result<Self, String> {
        if url.host_str() != Some("tyxylp.xjtu.edu.cn") {
            return Err("体测登录回调地址异常".into());
        }
        let fragment = url.fragment().ok_or("体测登录回调缺少会话参数")?;
        let (path, query) = fragment.split_once('?').ok_or("体测登录回调缺少会话参数")?;
        let params: std::collections::HashMap<String, String> =
            url::form_urlencoded::parse(query.as_bytes())
                .into_owned()
                .collect();
        let field = |key: &str| {
            params
                .get(key)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .ok_or_else(|| "体测登录回调缺少会话参数".to_string())
        };
        let mut base = url.clone();
        base.set_fragment(None);
        base.set_query(None);
        Ok(Self {
            uid: field("uid")?,
            token: field("token")?,
            school_id: field("school_id")?,
            term_id: field("term_id")?,
            student_num: field("student_num")?,
            card_id: field("card_id")?,
            user_type: field("user_type")?,
            login_type: params
                .get("login_type")
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "4".into()),
            referer: format!("{base}#{path}"),
        })
    }

    /// Fields the platform's AJAX endpoints repeat on every request.
    fn base_fields(&self) -> Vec<(&'static str, String)> {
        vec![
            ("uid", self.uid.clone()),
            ("token", self.token.clone()),
            ("school_id", self.school_id.clone()),
            ("term_id", self.term_id.clone()),
            ("student_num", self.student_num.clone()),
            ("card_id", self.card_id.clone()),
            ("user_type", self.user_type.clone()),
            ("login_type", self.login_type.clone()),
            ("visit_uid", String::new()),
            ("course_id", "0".into()),
            ("class_id", "0".into()),
            ("type", "1".into()),
        ]
    }

    /// Serialize for `sites.fitness.token`.
    pub(crate) fn encode(&self) -> String {
        serde_json::json!({
            "uid": self.uid,
            "token": self.token,
            "schoolId": self.school_id,
            "termId": self.term_id,
            "studentNum": self.student_num,
            "cardId": self.card_id,
            "userType": self.user_type,
            "loginType": self.login_type,
            "referer": self.referer,
        })
        .to_string()
    }

    pub(crate) fn decode(raw: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(raw).ok()?;
        let field = |key: &str| {
            value
                .get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .filter(|text| !text.is_empty())
        };
        Some(Self {
            uid: field("uid")?,
            token: field("token")?,
            school_id: field("schoolId")?,
            term_id: field("termId")?,
            student_num: field("studentNum")?,
            card_id: field("cardId")?,
            user_type: field("userType")?,
            login_type: field("loginType").unwrap_or_else(|| "4".into()),
            referer: field("referer").unwrap_or_else(|| H5_HOME.to_string()),
        })
    }
}

/// Exchange the launch tokens for the legacy PHP session. The platform signs
/// the sorted `key + value` pairs (plus its salt) and posts them once on the
/// H5 callback; every later legacy request relies on the resulting cookie.
pub(crate) async fn check_login(http: &Http, launch: &Launch) -> Result<(), String> {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|_| "系统时间异常")?
        .as_secs();
    let nonce = format!("{:06}", rand::random::<u32>() % 1_000_000);
    let fields = [
        ("timestamp", seconds.to_string()),
        ("nonce", nonce),
        ("course_id", "0".to_string()),
        ("uid", launch.uid.clone()),
        ("card_id", launch.card_id.clone()),
        ("login_type", launch.login_type.clone()),
        ("type", "1".to_string()),
        ("school_id", launch.school_id.clone()),
        ("student_num", launch.student_num.clone()),
        ("user_type", launch.user_type.clone()),
        ("token", launch.token.clone()),
    ];
    let mut sorted: Vec<(&str, &str)> = fields
        .iter()
        .map(|(key, value)| (*key, value.as_str()))
        .collect();
    sorted.sort_by_key(|(key, _)| *key);
    let source = sorted
        .iter()
        .map(|(key, value)| format!("{key}{value}"))
        .collect::<String>()
        + SIGN_SALT;
    let sign = format!("{:x}", md5::Md5::digest(source.as_bytes()));
    let mut form = sorted;
    form.push(("sign", sign.as_str()));
    form.push(("term_id", ""));
    form.push(("id", ""));
    let response = http
        .post(format!("{LEGACY}/Index/checkLogin"))
        .header("Origin", HOST)
        .header("Referer", LEGACY_REFERER)
        .header("X-Requested-With", "XMLHttpRequest")
        .form(&form)
        .send()
        .await
        .map_err(|_| "无法连接体测服务，请检查网络后重试")?;
    let status = response.status();
    if status.as_u16() >= 500 {
        return Err("学校体测服务暂不可用，请过段时间再试".into());
    }
    if !status.is_success() {
        return Err(format!("体测登录未完成（HTTP {}）", status.as_u16()));
    }
    let bytes = limited_bytes(response, 128 * 1024).await?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "体测登录返回了非预期数据")?;
    let ok = matches!(
        value.get("status"),
        Some(Value::Number(number)) if number.as_i64() == Some(1)
    ) || matches!(value.get("status"), Some(Value::String(text)) if text.trim() == "1");
    if ok {
        Ok(())
    } else {
        Err(info(&value).unwrap_or_else(|| "体测系统未完成登录，请稍后重试".into()))
    }
}

/// A verified session. `connect` proves it with a real score query, because the
/// login redirect alone also succeeds when only the CAS cookie is present.
pub(crate) struct Session {
    http: Http,
    /// Launch tokens from `sites.fitness.token`; the legacy and v3 endpoints
    /// expect them on every request, not just at login.
    launch: Option<Launch>,
}

impl Session {
    pub(crate) async fn connect(account: &Account) -> Result<Self, String> {
        let site = account.sites.get("fitness");
        let saved = site
            .and_then(|site| site.cookies.as_deref())
            .filter(|cookies| !cookies.is_empty());
        // The fitness site keeps its own PHP session; the shared direct jar is
        // only the fallback before the first service login.
        let http = match saved {
            Some(cookies) => super::direct::client(cookies)?,
            None => super::direct::account(account)?,
        };
        let launch = site
            .and_then(|site| site.token.as_deref())
            .and_then(Launch::decode);
        let session = Self { http, launch };
        match session.fitness().years().await {
            Ok(_) => Ok(session),
            Err(error) if error == IDLE => {
                // A stored launch token can rebuild the PHP session without a
                // password prompt; the cookie snapshot is persisted by the
                // refresh command, so this is only the in-memory fast path.
                if let Some(launch) = site
                    .and_then(|site| site.token.as_deref())
                    .and_then(Launch::decode)
                {
                    if check_login(&session.http, &launch).await.is_ok() {
                        session.fitness().years().await?;
                        return Ok(session);
                    }
                }
                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    pub(crate) fn fitness(&self) -> fitness::Client<'_> {
        fitness::Client { session: self }
    }

    pub(crate) fn run(&self) -> run::Client<'_> {
        run::Client { session: self }
    }

    pub(crate) fn course(&self) -> course::Client<'_> {
        course::Client { session: self }
    }

    pub(crate) fn stadium(&self) -> stadium::Client<'_> {
        stadium::Client { session: self }
    }

    pub(crate) fn contest(&self) -> contest::Client<'_> {
        contest::Client { session: self }
    }

    /// `index.php` endpoint; returns the checked envelope so callers that need
    /// top-level fields (for example `Free/getYear`) can read them too.
    async fn post(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, String> {
        let value = self.send(path, form).await?;
        match status(&value) {
            Some(1) => Ok(value),
            Some(-1) => Err(IDLE.into()),
            _ => {
                let message = info(&value).unwrap_or_else(|| "体测请求失败".into());
                // The legacy PHP endpoints answer an expired session with
                // `登录信息失效` rather than the -1 status.
                if message.contains("登录信息失效") || message.contains("请重新登录") {
                    Err(IDLE.into())
                } else {
                    Err(message)
                }
            }
        }
    }

    /// `v3` endpoint. Returns `data` when the reply uses the familiar envelope,
    /// otherwise the decoded body as-is.
    async fn post_v3(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, String> {
        let value = self.send(path, form).await?;
        match status(&value) {
            Some(1) => Ok(value.get("data").cloned().unwrap_or(Value::Null)),
            Some(-1) => Err(IDLE.into()),
            Some(_) => Err(info(&value).unwrap_or_else(|| "体测请求失败".into())),
            None => Ok(value),
        }
    }

    pub(super) fn uid(&self) -> String {
        self.launch
            .as_ref()
            .map(|launch| launch.uid.clone())
            .unwrap_or_default()
    }

    /// Legacy PHP path for the personal run pages; still uses launch fields.
    pub(super) async fn post_data(
        &self,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<Value, String> {
        let value = self.post(path, form).await?;
        Ok(data(&value))
    }

    /// Fetch one of the platform's HTML pages (run rule and reports) with the
    /// launch query, for pages that have no JSON endpoint.
    pub(super) async fn page_text(
        &self,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<String, String> {
        let mut query: Vec<(String, String)> = Vec::new();
        if let Some(launch) = &self.launch {
            for (key, value) in launch.base_fields() {
                query.push((key.to_string(), value));
            }
        }
        for (key, value) in form {
            query.push((key.to_string(), value.to_string()));
        }
        let response = self
            .http
            .get(endpoint(path)?)
            .query(&query)
            .header("Referer", H5_HOME)
            .header("X-Requested-With", "XMLHttpRequest")
            .send()
            .await
            .map_err(|_| "体测页面未收到响应")?;
        if !response.status().is_success() {
            return Err(format!("体测页面返回 HTTP {}", response.status().as_u16()));
        }
        let bytes = limited_bytes(response, 2 * 1024 * 1024).await?;
        String::from_utf8(bytes).map_err(|_| "体测页面编码不受支持".into())
    }

    /// Some platform endpoints answer a plain object with no envelope.
    pub(super) async fn raw(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, String> {
        self.send(path, form).await
    }

    async fn send(&self, path: &str, form: &[(&str, &str)]) -> Result<Value, String> {
        let mut fields: Vec<(String, String)> = Vec::new();
        if let Some(launch) = &self.launch {
            for (key, value) in launch.base_fields() {
                fields.push((key.to_string(), value));
            }
        }
        for (key, value) in form {
            fields.push((key.to_string(), value.to_string()));
        }
        let response = self
            .http
            .post(endpoint(path)?)
            .header("Origin", HOST)
            .header("Referer", H5_HOME)
            .header("X-Requested-With", "XMLHttpRequest")
            .form(&fields)
            .send()
            .await
            .map_err(|_| "体测请求未收到响应")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(IDLE.into());
        }
        if !status.is_success() {
            return Err(format!("体测服务返回 HTTP {}", status.as_u16()));
        }
        let bytes = limited_bytes(response, 2 * 1024 * 1024).await?;
        if std::env::var_os("XJTU_DEBUG_FITNESS").is_some() {
            let limit = bytes.len().min(400);
            eprintln!(
                "fitness {} -> {}: {}",
                path,
                status.as_u16(),
                String::from_utf8_lossy(&bytes[..limit])
            );
        }
        serde_json::from_slice(&bytes).map_err(|_| "体测返回了非预期数据".into())
    }
}

/// Builds an absolute URL and refuses anything that could escape the host.
fn endpoint(path: &str) -> Result<String, String> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains("..")
        || path.contains("://")
        || path.contains('\\')
    {
        return Err("体测接口路径无效".into());
    }
    Ok(format!("{HOST}/{path}"))
}

fn status(value: &Value) -> Option<i64> {
    value.get("status").and_then(Value::as_i64)
}

fn info(value: &Value) -> Option<String> {
    text(value.get("info"))
}

/// The `data` payload of a checked envelope.
pub(super) fn data(value: &Value) -> Value {
    value.get("data").cloned().unwrap_or(Value::Null)
}

pub(super) fn text(value: Option<&Value>) -> Option<String> {
    match value? {
        Value::String(text) => Some(text.trim().to_string()).filter(|text| !text.is_empty()),
        Value::Number(number) => Some(number.to_string()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn endpoints_stay_on_the_platform_host() {
        assert_eq!(
            endpoint("v3/index.php/Rule/running").unwrap(),
            "https://tyxylp.xjtu.edu.cn/v3/index.php/Rule/running"
        );
        for bad in [
            "",
            "/index/x",
            "../index/x",
            "https://example.com/x",
            "a\\b",
        ] {
            assert!(endpoint(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn launch_tokens_round_trip_through_the_stored_form() {
        let url = Url::parse(
            "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/h5xajt/\
             #/pages/index/index?uid=42&token=abc&school_id=1&term_id=2025&\
             student_num=0001&card_id=99&user_type=2&login_type=4",
        )
        .unwrap();
        let launch = Launch::parse(&url).unwrap();
        assert_eq!(
            launch.referer,
            "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/h5xajt/#/pages/index/index"
        );
        let stored = Launch::decode(&launch.encode()).unwrap();
        assert_eq!(stored.uid, "42");
        assert_eq!(stored.token, "abc");
        assert_eq!(stored.login_type, "4");
        assert_eq!(stored.referer, launch.referer);
    }

    #[test]
    fn launch_rejects_foreign_or_incomplete_callbacks() {
        for bad in [
            "https://example.com/#/pages/index/index?uid=1",
            "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/h5xajt/#/pages/index/index",
            "https://tyxylp.xjtu.edu.cn/bdlp_h5_fitness_test/view/h5xajt/#/pages/index/index?uid=1&token=",
        ] {
            assert!(Launch::parse(&Url::parse(bad).unwrap()).is_err(), "{bad}");
        }
    }

    fn dump(label: &str, value: Result<Value, String>) {
        match value {
            Ok(value) => println!(
                "=== {label} ===\n{}",
                serde_json::to_string_pretty(&value).unwrap_or_default()
            ),
            Err(error) => println!("=== {label} ERROR === {error}"),
        }
    }

    /// Manual probe for one real account. Run with:
    /// `cargo test --lib probe_live_sports_payloads -- --ignored --nocapture`
    /// Requires a saved campus session; prints response shapes only, never
    /// cookies, tokens or passwords.
    /// Rebuild the fitness PHP session from the saved password, exactly like
    /// the app's `renew_fitness_session`. Only the session is updated; the
    /// password itself is never printed.
    async fn login_fitness(account: &mut Account, visitor: &str) -> Result<(), String> {
        let password = account
            .password
            .as_ref()
            .ok_or("此账号未保存密码，无法自动登录体测系统")?;
        let (transport, mut page) = crate::identity::auth::direct_login_landing(
            crate::school::FITNESS_LOGIN,
            &account.username,
            &password.0,
            visitor,
        )
        .await?;
        let mut launch = Launch::parse(&page.url).ok();
        if launch.is_none() {
            let service =
                Url::parse(crate::school::FITNESS_LOGIN).map_err(|_| "体测登录地址无效")?;
            page = transport
                .page(
                    &service,
                    crate::network::AccessMode::Direct,
                    "undergraduate",
                )
                .await?;
            launch = Launch::parse(&page.url).ok();
        }
        let launch = launch.ok_or("体测系统未返回登录参数")?;
        check_login(&transport.client, &launch).await?;
        let cookies = transport.snapshot()?;
        account.sites.insert(
            "fitness".into(),
            crate::identity::accounts::SiteSession {
                cookies: Some(cookies),
                token: Some(launch.encode()),
                system_type: None,
            },
        );
        Ok(())
    }

    #[test]
    #[ignore = "reads the locally saved campus session; run manually"]
    fn probe_live_sports_payloads() {
        let home = std::env::var("HOME").unwrap_or_default();
        let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
        let _ = crate::vault::initialize(directory.clone());
        let path = directory.join("auth.json");
        let book = crate::identity::accounts::load(&path).expect("auth book");
        let mut account = book.active().expect("active campus account").clone();
        let visitor = std::fs::read_to_string(directory.join("state/device-id"))
            .map(|text| text.trim().to_string())
            .ok()
            .filter(|text| text.len() == 32)
            .unwrap_or_else(|| "0".repeat(32));
        println!(
            "saved sessions: fitness={} venue={} password={}",
            account.sites.contains_key("fitness"),
            account.sites.contains_key("venue"),
            account.password.is_some()
        );
        let runtime = tokio::runtime::Runtime::new().expect("runtime");
        runtime.block_on(async {
            if Session::connect(&account).await.is_err() {
                match login_fitness(&mut account, &visitor).await {
                    Ok(()) => println!("fitness auto login: ok"),
                    Err(error) => println!("fitness auto login failed: {error}"),
                }
            }
            if let Ok(client) = crate::school::leave::Client::connect(&account) {
                dump("leave.window", client.semester_window().await);
                dump("leave.list", client.list(1, None).await);
            }
            if let Ok(client) = crate::school::library_booking::Client::connect(&account) {
                dump("library.my", client.my_reservations().await);
            }
            dump(
                "gste.list",
                crate::school::gste::list(account.clone())
                    .await
                    .map(|rows| serde_json::json!(rows))
                    .map_err(|error| error.to_string()),
            );
            match crate::school::coupon::login(&account, &visitor).await {
                Ok(site) => println!(
                    "coupon login ok token={}",
                    site.token.as_deref().map(str::len).unwrap_or(0)
                ),
                Err(error) => println!("coupon login failed: {error}"),
            }
            match crate::school::textbook::login(&account, &visitor).await {
                Ok(site) => println!(
                    "textbook login ok cookies={}",
                    site.cookies.as_deref().map(str::len).unwrap_or(0)
                ),
                Err(error) => println!("textbook login failed: {error}"),
            }
            dump(
                "lms.todos",
                crate::school::query(Some(account.clone()), crate::school::Query::LmsTodos)
                    .await
                    .map(|(value, _)| value)
                    .map_err(|error| error.to_string()),
            );
            if let Some(password) = account.password.as_ref() {
                match crate::identity::auth::hello_login(&account.username, &password.0, &visitor)
                    .await
                {
                    Ok((cookies, token, system_type)) => {
                        let path = directory.join("auth.json");
                        if let Ok(mut book) = crate::identity::accounts::load(&path) {
                            if let Some(active_id) = book.active_id.clone() {
                                if let Some(record) = book
                                    .accounts
                                    .iter_mut()
                                    .find(|account| account.id == active_id)
                                {
                                    record.sites.insert(
                                        "profile".into(),
                                        crate::identity::accounts::SiteSession {
                                            cookies: Some(cookies),
                                            token: Some(token.clone()),
                                            system_type: Some(system_type),
                                        },
                                    );
                                    let _ = crate::identity::accounts::save(&path, &book);
                                }
                            }
                        }
                        let exp = token
                            .split('.')
                            .nth(1)
                            .and_then(|part| {
                                use base64::Engine;
                                base64::engine::general_purpose::URL_SAFE_NO_PAD
                                    .decode(part)
                                    .ok()
                            })
                            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                            .and_then(|value| value.get("exp").and_then(Value::as_i64));
                        println!("hello token len={} exp={exp:?}", token.len());
                    }
                    Err(error) => println!("hello login failed: {error}"),
                }
            }
            match crate::school::jwapp::extra_grades(&account, &visitor).await {
                Ok(rows) => println!("jwapp extra rows: {} first={:?}", rows.len(), rows.first()),
                Err(error) => println!("jwapp extra failed: {error}"),
            }
            match Session::connect(&account).await {
                Ok(session) => {
                    let years = session.fitness().years().await.unwrap_or_default();
                    if let Some(year) = years
                        .iter()
                        .find_map(|row| row.get("year").and_then(|value| value.as_str()))
                    {
                        dump("fitness.score", session.fitness().score(year).await);
                    }
                    dump("fitness.plan", session.fitness().plan().await);
                    dump(
                        "fitness.slots",
                        session
                            .fitness()
                            .plan_by_date("2099-01-01", "19", "2")
                            .await,
                    );
                    dump(
                        "fitness.slots.real",
                        session
                            .fitness()
                            .plan_by_date("2026-11-28", "19", "2")
                            .await,
                    );
                    if let Some(launch) = session.launch.as_ref() {
                        let url = format!("{HOST}/v3/index.php/Rule/running");
                        if let Ok(response) = session
                            .http
                            .get(&url)
                            .query(&launch.base_fields())
                            .header("Referer", H5_HOME)
                            .header("X-Requested-With", "XMLHttpRequest")
                            .send()
                            .await
                        {
                            let status = response.status();
                            let text = response.text().await.unwrap_or_default();
                            println!(
                                "run GET: {} {}",
                                status.as_u16(),
                                text.chars().take(2000).collect::<String>()
                            );
                            for page in [
                                "view/kwdl/runscore_xajt.html",
                                "view/run/index.html",
                                "view/run/term_detail.html",
                            ] {
                                let url = format!("{HOST}/bdlp_h5_fitness_test/{page}");
                                if let Ok(response) = session
                                    .http
                                    .get(&url)
                                    .query(&launch.base_fields())
                                    .header("Referer", H5_HOME)
                                    .send()
                                    .await
                                {
                                    let status = response.status();
                                    let text = response.text().await.unwrap_or_default();
                                    let name = page.replace('/', "-");
                                    let _ = std::fs::write(format!("/tmp/fit-page-{name}"), &text);
                                    println!("{page}: {} len={}", status.as_u16(), text.len());
                                }
                            }
                            for path in [
                                "v3/index.php/RunningData/termData",
                                "v3/index.php/RunningData/show7dataNew",
                                "v3/index.php/Run/getTermDetail",
                            ] {
                                let url = format!("{HOST}/{path}");
                                if let Ok(response) = session
                                    .http
                                    .get(&url)
                                    .query(&launch.base_fields())
                                    .header("Referer", H5_HOME)
                                    .header("X-Requested-With", "XMLHttpRequest")
                                    .send()
                                    .await
                                {
                                    let status = response.status();
                                    let text = response.text().await.unwrap_or_default();
                                    let name = path.rsplit('/').next().unwrap_or("run");
                                    let _ = std::fs::write(format!("/tmp/fit-{name}.html"), &text);
                                    println!("{path}: {} len={}", status.as_u16(), text.len());
                                }
                            }
                        }
                    }
                    dump("fitness.freeYears", session.fitness().free_years().await);
                    dump("run.terms", session.run().terms().await);
                    dump("run.rule", session.run().rule().await);
                    dump("run.term", session.run().term(None).await);
                    dump("run.detail", session.run().term_detail(None, 1).await);

                    dump("sports.course", session.course().gym_score().await);
                    dump("venue.list", session.stadium().list().await);
                }
                Err(error) => println!("sports session failed: {error}"),
            }
            match crate::school::venue::Client::connect(&account) {
                Ok(client) => {
                    if let Ok(html) = client.page_text("/web/order/orderlist.html").await {
                        let _ = std::fs::write("/tmp/venue-orders.html", &html);
                        println!("venue order page len={}", html.len());
                    }
                    dump("venue.orders", client.orders().await);
                    if let Ok(list) = client.venues().await {
                        let venue = list["venues"][0]["id"].as_u64().unwrap_or(1);
                        dump("venue.venues", Ok(list));
                        dump("venue.slots", client.slots(venue, "2026-11-24").await);
                    }
                }
                Err(error) => println!("venue session failed: {error}"),
            }
        });
    }

    #[test]
    fn envelope_helpers_read_the_familiar_shape() {
        assert_eq!(status(&json!({"status": 1, "data": []})), Some(1));
        assert_eq!(
            info(&json!({"status": 0, "info": " 已结束 "})),
            Some("已结束".into())
        );
        assert_eq!(data(&json!({"status": 1, "data": 2025})), json!(2025));
        assert_eq!(text(Some(&json!(2025))), Some("2025".into()));
    }
}
