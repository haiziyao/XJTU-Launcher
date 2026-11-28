//! 教材中心 adapter. The textbook centre is an independent SSO site: the
//! campus CAS session is exchanged for a 超星 cookie jar (`portal.chaoxing.com`)
//! and saved under `sites.textbook`. Only the public search endpoint is used;
//! the electronic textbook reader is out of scope.
//!
//! The site answers with a JSON envelope (`data.dataList`). A login page can
//! arrive with HTTP 200, so both the status and the body shape are checked.
use crate::{
    accounts::{Account, SiteSession},
    network::{limited_bytes, Transport},
};
use reqwest::{redirect::Policy, Client as Http};
use serde_json::{json, Value};
use std::{collections::HashSet, sync::OnceLock, time::Duration};
use url::Url;

const BASE: &str = "https://jiaocai.lib.xjtu.edu.cn";
const SEARCH: &str = "/engine2/search/search-list";
const CHAOXING_PORTAL: &str = "portal.chaoxing.com";
/// Entry used by a password-based renewal through `auth::service_login_landing`.
pub(crate) const LOGIN_URL: &str = BASE;
pub(crate) const LOGIN_REQUIRED: &str = "请先完成教材中心登录";
pub(crate) const LOGIN_EXPIRED: &str = "教材中心登录已失效，请重新登录";
const PAGE_SIZE: u32 = 20;
const MAX_PAGE: u32 = 200;
const MAX_KEYWORD: usize = 128;
const MAX_RESPONSE: usize = 8 * 1024 * 1024;
const MAX_CONTENT: usize = 2_000;

/// Cookies that prove the 超星 cookie-sync actually ran. The site names them
/// explicitly; a CAS ticket alone is not enough.
const SESSION_COOKIES: &[&str] = &["UID", "_d", "fid", "vc3", "uf", "p_auth_token", "SESSION"];

fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        Some(Value::Array(items)) => items
            .iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .filter(|item| !item.is_empty())
            .collect::<Vec<_>>()
            .join("、"),
        _ => String::new(),
    }
}

fn text_any(value: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|key| {
            let value = text(value.get(*key));
            (!value.is_empty()).then_some(value)
        })
        .unwrap_or_default()
}

fn number_any(value: &Value, pointers: &[&str]) -> Option<u64> {
    pointers.iter().find_map(|pointer| {
        let value = value.pointer(pointer)?;
        value
            .as_u64()
            .or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
    })
}

/// HTML descriptions are shown as text; block boundaries become newlines.
fn plain_text(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let (breaks, tags) = {
        static RE: OnceLock<(regex::Regex, regex::Regex)> = OnceLock::new();
        RE.get_or_init(|| {
            (
                regex::Regex::new(r"(?i)<(br|/p|/div|/li|/tr|/h[1-6])\b[^>]*>").unwrap(),
                regex::Regex::new(r"(?s)<[^>]*>").unwrap(),
            )
        })
    };
    let text = breaks.replace_all(html, "\n");
    let text = tags.replace_all(&text, "");
    let text = text
        .replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&");
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// Extract an ISBN-10 or ISBN-13 from the title/author/abstract. The search
/// response does not have a dedicated field, and the design shows the ISBN.
fn isbn_of(value: &str) -> Option<String> {
    // Collect runs of digits / separators first, then judge the whole run. A
    // regex with a bounded repeat can stop in the middle of a 13-digit ISBN and
    // mistake the prefix for an ISBN-10.
    let mut runs: Vec<String> = Vec::new();
    let mut current = String::new();
    for character in value.chars() {
        if character.is_ascii_digit()
            || matches!(character, 'X' | 'x')
            || character == '-'
            || character == ' '
        {
            current.push(character);
        } else if !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        runs.push(current);
    }
    for run in runs {
        let candidate: String = run
            .chars()
            .filter(|character| character.is_ascii_digit() || matches!(character, 'X' | 'x'))
            .collect();
        if candidate.len() == 13
            && (candidate.starts_with("978") || candidate.starts_with("979"))
            && candidate.bytes().all(|byte| byte.is_ascii_digit())
        {
            return Some(candidate);
        }
        if candidate.len() == 10
            && !candidate.starts_with("978")
            && !candidate.starts_with("979")
            && candidate.as_bytes()[..9].iter().all(u8::is_ascii_digit)
            && (candidate.as_bytes()[9].is_ascii_digit()
                || matches!(candidate.as_bytes()[9], b'X' | b'x'))
        {
            return Some(candidate);
        }
    }
    None
}

pub(crate) fn validate(keyword: &str, page: u32) -> Result<(), String> {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return Err("请输入教材关键词".into());
    }
    if keyword.chars().count() > MAX_KEYWORD || keyword.chars().any(char::is_control) {
        return Err("教材关键词无效或过长".into());
    }
    if !(1..=MAX_PAGE).contains(&page) {
        return Err("教材页码无效".into());
    }
    Ok(())
}

fn data_list(value: &Value) -> Option<&[Value]> {
    let mut nodes = vec![value];
    if let Some(data) = value.get("data") {
        nodes.push(data);
    }
    for node in nodes {
        if let Some(list) = node.as_array() {
            return Some(list);
        }
        for key in ["dataList", "list", "rows", "records"] {
            if let Some(list) = node.get(key).and_then(Value::as_array) {
                return Some(list);
            }
        }
    }
    None
}

fn row(item: &Value) -> Option<Value> {
    let id = text_any(item, &["id", "docId", "bookId"]);
    let title = text_any(item, &["title", "name", "bookName"]);
    if id.is_empty() && title.is_empty() {
        return None;
    }
    let app_id = text_any(item, &["appId", "app_id"]);
    let engine = text_any(item, &["engineInstanceId", "engine_instance_id"]);
    let author = text_any(item, &["author", "authors"]);
    let content = plain_text(&text_any(item, &["content", "summary", "description"]));
    let isbn = isbn_of(&format!("{title} {author} {content}"));
    let content = content.chars().take(MAX_CONTENT).collect::<String>();
    Some(json!({
        "id": id,
        "appId": app_id,
        "engineInstanceId": engine,
        "title": title,
        "author": author,
        "content": content,
        "isbn": isbn,
    }))
}

fn parse_search(value: &Value, keyword: &str, page: u32) -> Result<Value, String> {
    let list = data_list(value).ok_or("教材检索结果格式已变化")?;
    let total = number_any(
        value,
        &[
            "/data/total",
            "/data/totalCount",
            "/data/totalNum",
            "/total",
            "/totalCount",
        ],
    );
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for item in list {
        let Some(mapped) = row(item) else {
            continue;
        };
        let key = format!(
            "{}|{}|{}",
            mapped["id"].as_str().unwrap_or_default(),
            mapped["appId"].as_str().unwrap_or_default(),
            mapped["engineInstanceId"].as_str().unwrap_or_default()
        );
        if !seen.insert(key) {
            continue;
        }
        rows.push(mapped);
    }
    Ok(json!({
        "keyword": keyword,
        "page": page,
        "pageSize": PAGE_SIZE,
        "total": total,
        "hasMore": list.len() >= PAGE_SIZE as usize,
        "rows": rows,
    }))
}

pub struct Client {
    transport: Transport,
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        let site = account.sites.get("textbook").ok_or(LOGIN_REQUIRED)?;
        let cookies = site
            .cookies
            .as_deref()
            .filter(|cookies| !cookies.is_empty())
            .ok_or(LOGIN_REQUIRED)?;
        Self::with_cookies(cookies)
    }

    fn with_cookies(cookies: &str) -> Result<Self, String> {
        Ok(Self {
            transport: Transport::new(Some(cookies))?,
        })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Value, String> {
        let response = request
            .header("Referer", format!("{BASE}/"))
            .header("Accept", "application/json, text/plain, */*")
            .header("X-Requested-With", "XMLHttpRequest")
            .send()
            .await
            .map_err(|_| "无法连接教材中心，请检查网络后重试")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(LOGIN_EXPIRED.into());
        }
        if !status.is_success() {
            return Err(format!("教材中心服务暂不可用（HTTP {}）", status.as_u16()));
        }
        let bytes = limited_bytes(response, MAX_RESPONSE).await?;
        if String::from_utf8_lossy(&bytes)
            .trim_start()
            .starts_with('<')
        {
            return Err(LOGIN_EXPIRED.into());
        }
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "教材中心返回了非预期数据，登录可能已失效".to_string())?;
        if let Some(code) = value.get("code") {
            let code = code
                .as_i64()
                .or_else(|| code.as_str().and_then(|text| text.trim().parse().ok()));
            if matches!(code, Some(401) | Some(403)) {
                return Err(LOGIN_EXPIRED.into());
            }
        }
        if value.get("success").and_then(Value::as_bool) == Some(false) {
            let message = text(value.get("message"));
            if message.contains("登录") || message.contains("会话") {
                return Err(LOGIN_EXPIRED.into());
            }
            return Err(if message.is_empty() {
                "教材中心拒绝了检索".into()
            } else {
                format!("教材中心拒绝了检索：{message}")
            });
        }
        Ok(value)
    }

    pub async fn search(&self, keyword: &str, page: u32) -> Result<Value, String> {
        validate(keyword, page)?;
        let keyword = keyword.trim();
        let url = Url::parse_with_params(
            &format!("{BASE}{SEARCH}"),
            &[
                ("wfwfid", "17071".to_string()),
                ("keyWord", keyword.to_string()),
                ("pageIndex", page.to_string()),
                ("pageSize", PAGE_SIZE.to_string()),
                ("pageId", "13858".to_string()),
                ("searchStrategy", "0".to_string()),
                ("searchId", "10700".to_string()),
            ],
        )
        .map_err(|_| "教材检索地址无效")?;
        let value = self.send(self.transport.client.get(url)).await?;
        parse_search(&value, keyword, page)
    }
}

/// Search textbooks with the saved `sites.textbook` session. The command layer
/// renews that session through `login` when it is missing or expired.
pub async fn search(account: &Account, keyword: &str, page: u32) -> Result<Value, String> {
    validate(keyword, page)?;
    Client::connect(account)?.search(keyword, page).await
}

fn login_host(url: &Url) -> bool {
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.port_or_known_default() != Some(443)
    {
        return false;
    }
    matches!(
        url.host_str(),
        Some(
            "jiaocai.lib.xjtu.edu.cn"
                | "login.xjtu.edu.cn"
                | "org.xjtu.edu.cn"
                | "portal.chaoxing.com"
        )
    )
}

fn has_session_cookies(transport: &Transport) -> bool {
    let Ok(jar) = transport.cookies.lock() else {
        return false;
    };
    let names: HashSet<String> = jar
        .iter_unexpired()
        .map(|cookie| cookie.name().to_string())
        .collect();
    names.contains("UID") && SESSION_COOKIES.iter().any(|name| names.contains(*name))
}

/// Exchange the account's saved CAS session for the 超星 cookie jar. The
/// campus CAS session must still be valid; a stale one is reported instead of
/// looping through the SSO chain. Password-based renewal belongs in the
/// command layer because it also has to save the new account record.
pub(crate) async fn login(account: &Account, visitor: &str) -> Result<SiteSession, String> {
    let mut last_error = None;
    for saved in [
        account.direct_cookies.as_deref(),
        Some(account.cookies.as_str()),
    ]
    .into_iter()
    .flatten()
    {
        match login_with(saved).await {
            Ok(session) => return Ok(session),
            Err(error) => last_error = Some(error),
        }
    }
    let password = account.password.as_ref().ok_or_else(|| {
        last_error
            .clone()
            .unwrap_or_else(|| "需要重新登录校园账号".into())
    })?;
    let (transport, _) = crate::identity::auth::direct_login_landing(
        LOGIN_URL,
        &account.username,
        &password.0,
        visitor,
    )
    .await?;
    let saved = transport.snapshot()?;
    login_with(&saved).await
}

async fn login_with(saved: &str) -> Result<SiteSession, String> {
    let transport = Transport::new(Some(saved))?;
    let http = Http::builder()
        .user_agent(crate::network::USER_AGENT)
        .use_native_tls()
        .cookie_provider(transport.cookies.clone())
        .redirect(Policy::custom(|attempt| {
            if login_host(attempt.url()) {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| "无法创建教材中心连接")?;
    let entry = Url::parse(LOGIN_URL).map_err(|_| "教材中心地址无效")?;
    // The SSO chain is: jiaocai -> CAS -> portal.chaoxing.com -> cookie sync
    // -> jiaocai. Requesting the entry more than once covers the last hop when
    // the portal answers with its own page first.
    for _ in 0..3 {
        let response = http
            .get(entry.clone())
            .send()
            .await
            .map_err(|_| "无法连接教材中心，请检查网络后重试")?;
        let host = response.url().host_str().unwrap_or("未知页面").to_string();
        if host == "login.xjtu.edu.cn" || host == "org.xjtu.edu.cn" {
            return Err("教材中心需要重新登录校园账号".into());
        }
        if host == CHAOXING_PORTAL {
            let mut sync = Url::parse(&format!(
                "https://{CHAOXING_PORTAL}/entry/sso-login/cookie/sync"
            ))
            .map_err(|_| "教材中心同步地址无效")?;
            sync.set_query(response.url().query());
            let _ = http
                .get(sync)
                .send()
                .await
                .map_err(|_| "教材中心没有完成超星会话同步，请检查网络后重试".to_string())?;
            continue;
        }
        if host == "jiaocai.lib.xjtu.edu.cn" && response.status().is_success() {
            if !has_session_cookies(&transport) {
                return Err("教材中心没有完成超星会话同步，请稍后重试".into());
            }
            return Ok(SiteSession {
                cookies: Some(transport.snapshot()?),
                token: None,
                system_type: None,
            });
        }
        return Err(format!("教材中心没有完成登录（停留在 {host}），请稍后重试"));
    }
    Err("教材中心登录跳转次数过多，请重新登录校园账号".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_rows_are_deduped_and_html_is_plain_text() {
        let value = json!({
            "data": {
                "dataList": [
                    {
                        "id": 1,
                        "appId": 2,
                        "engineInstanceId": 3,
                        "title": "数据结构",
                        "author": "严蔚敏",
                        "content": "<p>ISBN 978-7-302-12345-6</p><p>第二段</p>"
                    },
                    {
                        "id": 1,
                        "appId": 2,
                        "engineInstanceId": 3,
                        "title": "数据结构（重复）",
                        "author": "严蔚敏"
                    },
                    {"title": "没有编号"},
                    {"author": "缺少标题和编号"}
                ],
                "total": "2"
            }
        });
        let parsed = parse_search(&value, "数据结构", 1).unwrap();
        let rows = parsed["rows"].as_array().unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["title"], "数据结构");
        assert_eq!(rows[0]["isbn"], "9787302123456");
        assert_eq!(rows[0]["content"], "ISBN 978-7-302-12345-6\n第二段");
        assert_eq!(parsed["total"], 2);
        assert_eq!(parsed["hasMore"], false);
    }

    #[test]
    fn search_answers_may_wrap_the_list() {
        let item = json!({"id": 1, "title": "教材"});
        for answer in [
            json!([item]),
            json!({"data": [item]}),
            json!({"data": {"list": [item]}}),
            json!({"rows": [item]}),
            json!({"records": [item]}),
        ] {
            let parsed = parse_search(&answer, "教材", 1).unwrap();
            assert_eq!(parsed["rows"].as_array().unwrap().len(), 1);
        }
        assert!(parse_search(&json!({"message": "ok"}), "教材", 1).is_err());
    }

    #[test]
    fn isbn_extraction_accepts_10_and_13_digits() {
        assert_eq!(
            isbn_of("《数据结构》ISBN 978-7-302-12345-6").as_deref(),
            Some("9787302123456")
        );
        assert_eq!(isbn_of("ISBN 0-306-40615-2").as_deref(), Some("0306406152"));
        assert_eq!(isbn_of("没有书号"), None);
    }

    #[test]
    fn keyword_and_page_are_bounded() {
        assert!(validate("数据结构", 1).is_ok());
        assert!(validate("", 1).is_err());
        assert!(validate("书", 0).is_err());
        assert!(validate("书", MAX_PAGE + 1).is_err());
        assert!(validate(&"x".repeat(MAX_KEYWORD + 1), 1).is_err());
    }

    #[test]
    fn only_https_sso_hosts_are_followed() {
        for good in [
            "https://jiaocai.lib.xjtu.edu.cn/",
            "https://login.xjtu.edu.cn/cas/login",
            "https://portal.chaoxing.com/entry/sso-login/cookie/sync",
        ] {
            assert!(login_host(&Url::parse(good).unwrap()), "{good}");
        }
        for bad in [
            "http://jiaocai.lib.xjtu.edu.cn/",
            "https://jiaocai.lib.xjtu.edu.cn.evil.test/",
            "https://u:p@jiaocai.lib.xjtu.edu.cn/",
            "https://chaoxing.com/",
        ] {
            assert!(!login_host(&Url::parse(bad).unwrap()), "{bad}");
        }
    }
}
