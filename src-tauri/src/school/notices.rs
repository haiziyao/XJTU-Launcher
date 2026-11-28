//! Public campus notice boards. No account or cookie is involved: the channel
//! list is closed, every page is HTTPS on an `xjtu.edu.cn` host, and only the
//! title, category, date and link are returned.
use crate::network::campus_web_url;
use scraper::{Html, Selector};
use serde_json::{json, Value};
use std::{sync::OnceLock, time::Duration};
use url::Url;

/// Notice pages are simple list pages; anything larger is not a list we know.
const MAX_PAGE_BYTES: usize = 2 * 1024 * 1024;
const MAX_LIMIT: u32 = 50;
const MAX_PARSE: usize = 100;

pub struct Channel {
    pub id: &'static str,
    pub name: &'static str,
    pub level: &'static str,
    pub url: &'static str,
}

/// A closed list keeps the Agent from turning this tool into an open web fetch.
pub const CHANNELS: &[Channel] = &[
    Channel {
        id: "dean",
        name: "教务处教学通知",
        level: "undergraduate",
        url: "https://dean.xjtu.edu.cn/jxxx/jxtz2.htm",
    },
    Channel {
        id: "dean-exam",
        name: "教务处考试安排",
        level: "undergraduate",
        url: "https://dean.xjtu.edu.cn/jxxx/jxtz2/ksap.htm",
    },
    Channel {
        id: "dean-course",
        name: "教务处课程安排",
        level: "undergraduate",
        url: "https://dean.xjtu.edu.cn/jxxx/jxtz2/kcap.htm",
    },
    Channel {
        id: "dean-competition",
        name: "教务处竞赛大创",
        level: "undergraduate",
        url: "https://dean.xjtu.edu.cn/jxxx/jxtz2/jsdc.htm",
    },
    Channel {
        id: "xsc",
        name: "学生处通知公告",
        level: "undergraduate",
        url: "https://xsc.xjtu.edu.cn/xgdt/tzgg.htm",
    },
    Channel {
        id: "gs",
        name: "研究生院培养工作",
        level: "graduate",
        url: "https://gs.xjtu.edu.cn/tzgg/pygz.htm",
    },
    Channel {
        id: "nic",
        name: "网络信息中心通知公告",
        level: "all",
        url: "https://nic.xjtu.edu.cn/xwzx/tzgg.htm",
    },
];

pub fn channels() -> Value {
    json!({
        "channels": CHANNELS
            .iter()
            .map(|channel| json!({
                "id": channel.id,
                "name": channel.name,
                "level": channel.level,
            }))
            .collect::<Vec<_>>()
    })
}

pub fn validate(channel: &str, limit: u32) -> Result<(), String> {
    if find(channel).is_none() {
        return Err("请选择有效的通知栏目".into());
    }
    if !(1..=MAX_LIMIT).contains(&limit) {
        return Err(format!("每次最多读取 {MAX_LIMIT} 条通知"));
    }
    Ok(())
}

fn find(id: &str) -> Option<&'static Channel> {
    CHANNELS.iter().find(|channel| channel.id == id)
}

pub async fn list(channel: &str, limit: u32) -> Result<Value, String> {
    validate(channel, limit)?;
    let channel = find(channel).ok_or("请选择有效的通知栏目")?;
    let page = Url::parse(channel.url).map_err(|_| "通知栏目地址无效")?;
    if !campus_web_url(&page) {
        return Err("通知栏目地址不受支持".into());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(crate::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建通知连接")?;
    let mut response = client
        .get(page.clone())
        .send()
        .await
        .map_err(|_| "无法连接通知栏目，请检查网络后重试")?;
    if !response.status().is_success() {
        return Err(format!(
            "通知栏目暂不可用（HTTP {}）",
            response.status().as_u16()
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "读取通知栏目时网络中断")?
    {
        if body.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err("通知栏目页面过大，已停止读取".into());
        }
        body.extend_from_slice(&chunk);
    }
    let html = String::from_utf8_lossy(&body);
    // Parse more than requested so pinned or out-of-order entries cannot hide
    // a newer notice, then sort by date and keep the requested number.
    let mut items = parse(&page, &html, MAX_PARSE);
    if items.is_empty() {
        return Err("没有从该栏目读取到通知，页面结构可能已变化".into());
    }
    items.sort_by(|left, right| {
        right["date"]
            .as_str()
            .unwrap_or_default()
            .cmp(left["date"].as_str().unwrap_or_default())
    });
    items.truncate(limit as usize);
    Ok(json!({
        "channel": channel.id,
        "name": channel.name,
        "url": channel.url,
        "items": items,
    }))
}

/* ---- article body (the detail pane) ---- */

const MAX_ARTICLE_BYTES: usize = 4 * 1024 * 1024;
const MAX_BODY_CHARS: usize = 400_000;

/// A detail request still carries a URL, so it is checked on its own: HTTPS on
/// one of the channel hosts, and an article path rather than the front page.
fn article_url(text: &str) -> Result<Url, String> {
    let url = Url::parse(text).map_err(|_| "通知链接无效")?;
    if url.scheme() != "https" {
        return Err("仅支持 HTTPS 通知链接".into());
    }
    let host = url.host_str().unwrap_or_default();
    let known = CHANNELS.iter().any(|channel| {
        Url::parse(channel.url)
            .ok()
            .and_then(|base| base.host_str().map(str::to_string))
            .as_deref()
            == Some(host)
    });
    if !known || !(url.path().contains("/info/") || url.path().ends_with("content.jsp")) {
        return Err("该链接不是通知正文页面".into());
    }
    Ok(url)
}

pub fn validate_detail(text: &str) -> Result<(), String> {
    article_url(text).map(|_| ())
}

pub async fn detail(text: &str) -> Result<Value, String> {
    let page = article_url(text)?;
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .redirect(reqwest::redirect::Policy::none())
        .user_agent(crate::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建通知连接")?;
    let mut response = client
        .get(page.clone())
        .send()
        .await
        .map_err(|_| "无法连接通知正文，请检查网络后重试")?;
    if !response.status().is_success() {
        return Err(format!(
            "通知正文暂不可用（HTTP {}）",
            response.status().as_u16()
        ));
    }
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "读取通知正文时网络中断")?
    {
        if body.len() + chunk.len() > MAX_ARTICLE_BYTES {
            return Err("通知正文页面过大，已停止读取".into());
        }
        body.extend_from_slice(&chunk);
    }
    parse_article(&page, &String::from_utf8_lossy(&body))
}

fn parse_article(page: &Url, html: &str) -> Result<Value, String> {
    let document = Html::parse_document(html);
    let content = Selector::parse("#vsb_content, .v_news_content, article, .article-content")
        .expect("selector");
    let node = document
        .select(&content)
        .next()
        .ok_or("没有读取到通知正文，页面结构可能已变化")?;
    let mut inner = absolutize(&node.inner_html(), page);
    inner = strip_blocks(&inner);
    if inner.chars().count() > MAX_BODY_CHARS {
        inner = inner.chars().take(MAX_BODY_CHARS).collect::<String>();
    }
    Ok(json!({
        "title": article_title(&document),
        "html": inner,
        "attachments": attachments(&document, page),
    }))
}

/// Removes what the reader must not execute or embed, and the inline styling
/// the CMS writes (font sizes and line heights that fight the app's typography).
fn strip_blocks(html: &str) -> String {
    let mut text = html.to_string();
    for pattern in [
        r"(?is)<script\b.*?</script\s*>",
        r"(?is)<style\b.*?</style\s*>",
        r"(?is)<iframe\b.*?</iframe\s*>",
        r"(?is)<object\b.*?</object\s*>",
        r"(?is)<embed\b[^>]*>",
        r"(?is)<!--.*?-->",
    ] {
        if let Ok(re) = regex::Regex::new(pattern) {
            text = re.replace_all(&text, "").into_owned();
        }
    }
    // Inline styles and class names belong to the school's own CSS.
    if let Ok(re) = regex::Regex::new(r#"(?i)\s(?:style|class|id|lang)="[^"]*""#) {
        text = re.replace_all(&text, "").into_owned();
    }
    text
}

/// The CMS writes relative links and images; the app needs absolute ones.
fn absolutize(html: &str, page: &Url) -> String {
    let re = regex::Regex::new(r#"(?i)\s(href|src|data-src)="([^"]*)""#).expect("url regex");
    re.replace_all(html, |caps: &regex::Captures| {
        let attr = &caps[1];
        let raw = caps[2].trim();
        if raw.is_empty() || raw.starts_with('#') || raw.starts_with("data:") {
            return caps[0].to_string();
        }
        match page.join(raw) {
            Ok(absolute) if matches!(absolute.scheme(), "http" | "https") => {
                format!(" {attr}=\"{}\"", absolute)
            }
            _ => String::new(),
        }
    })
    .into_owned()
}

fn article_title(document: &Html) -> String {
    let heading = Selector::parse("h1").expect("selector");
    if let Some(title) = document
        .select(&heading)
        .map(|node| collapse(&node.text().collect::<String>()))
        .find(|title| !title.is_empty())
    {
        return title;
    }
    let title = Selector::parse("title").expect("selector");
    document
        .select(&title)
        .next()
        .map(|node| collapse(&node.text().collect::<String>()))
        .map(|text| {
            // "关于…的通知-西安交通大学教务处": keep the part before the site name.
            text.split('-').next().unwrap_or(&text).trim().to_string()
        })
        .unwrap_or_default()
}

const FILE_EXTENSIONS: [&str; 10] = [
    ".pdf", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".zip", ".rar", ".7z",
];

fn attachments(document: &Html, page: &Url) -> Vec<Value> {
    let link = Selector::parse("a[href]").expect("selector");
    let mut items: Vec<Value> = Vec::new();
    for anchor in document.select(&link) {
        let href = anchor.value().attr("href").unwrap_or_default();
        let lower = href.to_lowercase();
        if !FILE_EXTENSIONS.iter().any(|ext| lower.contains(ext)) {
            continue;
        }
        let Ok(target) = page.join(href) else {
            continue;
        };
        if !campus_web_url(&target) {
            continue;
        }
        let name = collapse(&anchor.text().collect::<String>());
        let name = if name.is_empty() {
            target
                .path_segments()
                .and_then(|mut segments| segments.next_back())
                .unwrap_or("附件")
                .to_string()
        } else {
            name
        };
        let url = target.to_string();
        if items
            .iter()
            .any(|item| item.get("url").and_then(Value::as_str) == Some(url.as_str()))
        {
            continue;
        }
        items.push(json!({ "name": name, "url": url }));
    }
    items
}

fn parse(page: &Url, html: &str, limit: usize) -> Vec<Value> {
    let document = Html::parse_document(html);
    let row = Selector::parse("li").expect("selector");
    let link = Selector::parse("a[href]").expect("selector");
    let heading = Selector::parse("h2").expect("selector");
    let span = Selector::parse("span").expect("selector");
    let mut items = Vec::new();
    let mut seen: Vec<Url> = Vec::new();
    for entry in document.select(&row) {
        let Some(anchor) = entry
            .select(&link)
            .find(|anchor| anchor.value().attr("href").is_some_and(article_link))
        else {
            continue;
        };
        let href = anchor.value().attr("href").unwrap_or_default();
        let Ok(target) = page.join(href) else {
            continue;
        };
        if !campus_web_url(&target) || seen.contains(&target) {
            continue;
        }
        let raw = collapse(&anchor.text().collect::<String>());
        let (category, bare) = strip_category(&raw);
        let title = anchor
            .select(&heading)
            .next()
            .map(|heading| collapse(&heading.text().collect::<String>()))
            .filter(|title| !title.is_empty())
            .or_else(|| {
                anchor
                    .value()
                    .attr("title")
                    .map(collapse)
                    .filter(|title| !title.is_empty())
            })
            .unwrap_or(bare);
        let title = clean_title(&title);
        if title.is_empty() {
            continue;
        }
        let date = entry
            .select(&span)
            .find_map(|span| span_date(&collapse(&span.text().collect::<String>())))
            .or_else(|| find_date(&entry.text().collect::<String>()))
            .unwrap_or_default();
        seen.push(target.clone());
        items.push(json!({
            "title": title,
            "category": category,
            "date": date,
            "url": target.to_string(),
        }));
        if items.len() >= limit {
            break;
        }
    }
    items
}

/// Article links on the school CMS point at `/info/...` or a `content.jsp`
/// query; this keeps navigation, pagination and footer links out.
fn article_link(href: &str) -> bool {
    href.contains("/info/") || href.contains("wbnewsid=") || href.starts_with("content.jsp")
}

fn strip_category(raw: &str) -> (String, String) {
    for (open, close) in [('[', ']'), ('【', '】')] {
        if let Some(rest) = raw.strip_prefix(open) {
            if let Some(end) = rest.find(close) {
                return (
                    rest[..end].trim().to_string(),
                    rest[end + close.len_utf8()..].trim().to_string(),
                );
            }
        }
    }
    (String::new(), raw.trim().to_string())
}

/// Titles on some channels carry the date inside the link text ("…通知
/// 2026-11-17"), which then appeared twice: once in the title, once in the
/// date column. Strip a trailing date and a trailing category bracket.
fn clean_title(raw: &str) -> String {
    let (_, mut title) = strip_category(raw);
    if let Some(found) = trailing_date().find(&title) {
        title = format!("{} {}", &title[..found.start()], &title[found.end()..]);
    }
    if let Some(end) = title.rfind(']') {
        // Only a bracket that closes the title is a category marker; one in the
        // middle ("关于[附件]的说明") is part of the text.
        if title[end + 1..].trim().is_empty() {
            if let Some(start) = title[..end].rfind('[') {
                if start > 0 {
                    title = title[..start].to_string();
                }
            }
        }
    }
    collapse(&title)
}

fn trailing_date() -> &'static regex::Regex {
    static TRAILING: OnceLock<regex::Regex> = OnceLock::new();
    TRAILING.get_or_init(|| {
        regex::Regex::new(r"(?:\s|^)(\d{4})[-/](\d{1,2})[-/](\d{1,2})\s*$").expect("date regex")
    })
}

fn collapse(text: &str) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\u{200b}', "")
        .trim()
        .to_string()
}

fn date_regex() -> &'static regex::Regex {
    static DATE: OnceLock<regex::Regex> = OnceLock::new();
    DATE.get_or_init(|| {
        regex::Regex::new(r"(\d{4})[-/年](\d{1,2})[-/月](\d{1,2})").expect("date regex")
    })
}

fn dashes_regex() -> &'static regex::Regex {
    static DASHES: OnceLock<regex::Regex> = OnceLock::new();
    DASHES.get_or_init(|| {
        // The day and month may be separate elements with no space between
        // them once the text nodes are concatenated ("252026/06").
        regex::Regex::new(r"^(\d{1,2})\s*(\d{4})[-/](\d{1,2})$").expect("date regex")
    })
}

fn find_date(text: &str) -> Option<String> {
    let found = date_regex().captures(text)?;
    let year: u32 = found.get(1)?.as_str().parse().ok()?;
    let month: u32 = found.get(2)?.as_str().parse().ok()?;
    let day: u32 = found.get(3)?.as_str().parse().ok()?;
    date(year, month, day)
}

/// Some list templates split the day from the month, for example a card that
/// reads "25 2026/06".
fn span_date(text: &str) -> Option<String> {
    if let Some(date) = find_date(text) {
        return Some(date);
    }
    let found = dashes_regex().captures(text)?;
    let day: u32 = found.get(1)?.as_str().parse().ok()?;
    let year: u32 = found.get(2)?.as_str().parse().ok()?;
    let month: u32 = found.get(3)?.as_str().parse().ok()?;
    date(year, month, day)
}

fn date(year: u32, month: u32, day: u32) -> Option<String> {
    if !(2000..=2200).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    Some(format!("{year:04}-{month:02}-{day:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The detail request accepts only article pages on the channel hosts.
    #[test]
    fn detail_rejects_foreign_and_non_article_urls() {
        assert!(validate_detail("https://dean.xjtu.edu.cn/info/1180/10646.htm").is_ok());
        assert!(validate_detail("http://dean.xjtu.edu.cn/info/1180/10646.htm").is_err());
        assert!(validate_detail("https://example.com/info/1/1.htm").is_err());
        assert!(validate_detail("https://dean.xjtu.edu.cn/jxxx/jxtz2.htm").is_err());
        assert!(validate_detail("not a url").is_err());
    }

    /// The article body keeps text, links, images and attachments, drops the
    /// CMS styling and scripts, and turns relative URLs into absolute ones.
    #[test]
    fn article_body_is_cleaned_and_links_are_absolute() {
        let page = Url::parse("https://dean.xjtu.edu.cn/info/1180/10646.htm").expect("page");
        let html = r#"<html><head><title>通知标题-西安交通大学教务处</title></head><body>
            <div id="vsb_content">
              <script>alert(1)</script>
              <p style="font-size:21px">正文第一段</p>
              <p><img src="../../__local/a.png" onerror="alert(1)"></p>
              <p><a href="/info/1180/file.pdf">附件一</a></p>
            </div></body></html>"#;
        let value = parse_article(&page, html).expect("detail");
        let body = value["html"].as_str().unwrap();
        assert!(!body.contains("<script"));
        assert!(!body.contains("style="));
        assert!(body.contains("正文第一段"));
        assert!(body.contains("https://dean.xjtu.edu.cn/__local/a.png"));
        assert!(body.contains("https://dean.xjtu.edu.cn/info/1180/file.pdf"));
        assert_eq!(value["title"], "通知标题");
        let attachments = value["attachments"].as_array().unwrap();
        assert_eq!(attachments.len(), 1);
        assert_eq!(attachments[0]["name"], "附件一");
    }

    fn parse_page(html: &str, limit: usize) -> Vec<Value> {
        parse(
            &Url::parse("https://dean.xjtu.edu.cn/jxxx/jxtz2.htm").expect("page"),
            html,
            limit,
        )
    }

    #[test]
    fn dean_lists_keep_category_title_and_date() {
        let items = parse_page(
            r#"<ul class="list">
                <li><a href="../info/1176/10470.htm"><i>[培养方案]</i>关于劳动教育的通知</a><span>2026-09-18</span></li>
                <li><a href="jxtz2/624.htm">2</a></li>
            </ul>"#,
            10,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["title"], "关于劳动教育的通知");
        assert_eq!(items[0]["category"], "培养方案");
        assert_eq!(items[0]["date"], "2026-09-18");
        assert_eq!(
            items[0]["url"],
            "https://dean.xjtu.edu.cn/info/1176/10470.htm"
        );
    }

    /// Some templates put the date inside the link text, and Chinese-bracket
    /// categories were not stripped; both made the row read twice.
    #[test]
    fn title_drops_embedded_date_and_bracketed_category() {
        let items = parse_page(
            r#"<ul>
                <li><a href="../info/1/1.htm">【培养方案】关于劳动教育的通知 2026-09-18</a><span>2026-09-18</span></li>
                <li><a href="../info/1/2.htm">关于选课的通知[考试安排]</a><span>2026-09-19</span></li>
            </ul>"#,
            10,
        );
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["title"], "关于劳动教育的通知");
        assert_eq!(items[0]["category"], "培养方案");
        assert_eq!(items[0]["date"], "2026-09-18");
        assert_eq!(items[1]["title"], "关于选课的通知");
    }

    #[test]
    fn student_affairs_day_month_split_is_understood() {
        let items = parse_page(
            r#"<ul><li>
                <span><b>25</b><i>2026/06</i></span>
                <a href="../info/1060/16675.htm" title="勤工助学通知">
                  <h2>关于开展勤工助学岗位设置的通知</h2>
                  <p>正文里还有一个 2024年 的旧日期，不应被采用。</p>
                </a>
            </li></ul>"#,
            10,
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["title"], "关于开展勤工助学岗位设置的通知");
        assert_eq!(items[0]["date"], "2026-06-25");
    }

    #[test]
    fn notices_stop_at_the_limit_and_skip_foreign_hosts() {
        let html = r#"<ul>
            <li><span class="time fr">2026-10-20</span><a href="../info/1146/1.htm">第一条</a></li>
            <li><span class="time fr">2026-10-19</span><a href="https://example.test/info/1146/2.htm">外站</a></li>
            <li><span class="time fr">2026-10-18</span><a href="../info/1146/3.htm">第三条</a></li>
        </ul>"#;
        let items = parse_page(html, 1);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["title"], "第一条");
        let all = parse_page(html, 10);
        assert_eq!(all.len(), 2);
    }

    /// Manual probe: reads one public article page and prints its shape.
    #[tokio::test]
    #[ignore = "live probe; reads one public article page"]
    async fn live_notice_detail_probe() {
        let article = "https://dean.xjtu.edu.cn/info/1180/10646.htm";
        let value = detail(article).await.expect("detail");
        let body = value["html"].as_str().unwrap_or("");
        println!(
            "title={} html_len={} attachments={}",
            value["title"].as_str().unwrap_or(""),
            body.chars().count(),
            value["attachments"]
                .as_array()
                .map(|items| items.len())
                .unwrap_or(0)
        );
        assert!(body.contains("<p"));
    }

    /// Manual probe: reads every public channel once. It prints only counts,
    /// dates and titles from public pages.
    #[tokio::test]
    #[ignore = "live probe; reads public notice pages"]
    async fn live_notice_channels_probe() {
        for channel in CHANNELS {
            match list(channel.id, 5).await {
                Ok(value) => {
                    let items = value["items"].as_array().cloned().unwrap_or_default();
                    println!(
                        "{} items={} first={} {}",
                        channel.id,
                        items.len(),
                        items
                            .first()
                            .map(|item| item["date"].as_str().unwrap_or(""))
                            .unwrap_or(""),
                        items
                            .first()
                            .map(|item| item["title"].as_str().unwrap_or(""))
                            .unwrap_or("")
                    );
                }
                Err(error) => println!("{} error: {error}", channel.id),
            }
        }
    }

    #[test]
    fn notice_parameters_are_closed_and_bounded() {
        assert!(validate("dean", 10).is_ok());
        assert!(validate("https://example.test", 10).is_err());
        assert!(validate("dean", 0).is_err());
        assert!(validate("dean", MAX_LIMIT + 1).is_err());
    }
}
