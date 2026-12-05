//! Graduate academic system (研究生管理信息系统, GMIS) adapter.
//!
//! Read-only: this module fetches the grade page, derives the semesters those
//! grades belong to, and answers the pages GMIS does not provide explicitly.
//! Protocol adapted from the reference toolbox's `gmis/score.py`; the HTML is
//! parsed here and only its display text is returned.
use super::queries::Query;
use crate::launcher::{
    accounts::Account,
    network::{AccessMode, Page, Transport},
};
use scraper::{ElementRef, Html, Selector};
use serde_json::{Value, json};
use std::sync::OnceLock;
use url::Url;

/// OAuth entry (appId 1036). The registered redirect URI is plain HTTP; the
/// transport keeps only the issued code and exchanges it over HTTPS.
pub const LOGIN: &str = "https://org.xjtu.edu.cn/openplatform/oauth/authorize?appId=1036&state=xjtu&redirectUri=http%3A%2F%2Fgmis.xjtu.edu.cn%2Fpyxx%2Fsso%2Flogin&responseType=code&scope=user_info";
const BASE: &str = "https://gmis.xjtu.edu.cn";
const SCORES: &str = "/pyxx/pygl/xscjcx/index";
const DEGREE: &str = "postgraduate";

pub struct Client {
    pub transport: Transport,
    scores: String,
}

impl Client {
    /// Builds a session from the saved CAS jar and fetches the grade page once.
    /// Both grades and the derived term list come from that page.
    pub async fn connect(account: &Account) -> Result<Self, String> {
        let transport = Transport::new(Some(&account.cookies))?;
        let page = match Self::fetch(&transport, account.mode).await {
            Ok(page) if signed_in(&page) => page,
            _ => {
                Self::login(&transport, account.mode).await?;
                let page = Self::fetch(&transport, account.mode).await?;
                if !signed_in(&page) {
                    return Err("研究生系统未返回成绩页面，请稍后重试或重新登录校园账号".into());
                }
                page
            }
        };
        Ok(Self {
            transport,
            scores: page.html,
        })
    }

    async fn fetch(transport: &Transport, mode: AccessMode) -> Result<Page, String> {
        let url = Url::parse(&format!("{BASE}{SCORES}")).map_err(|_| "研究生系统地址无效")?;
        transport.page(&url, mode, DEGREE).await
    }

    async fn login(transport: &Transport, mode: AccessMode) -> Result<(), String> {
        let url = Url::parse(LOGIN).map_err(|_| "研究生系统登录地址无效")?;
        let page = transport.page(&url, mode, DEGREE).await?;
        if signed_in(&page) {
            Ok(())
        } else {
            Err("研究生系统登录态已失效，请在校园账号中重新登录后再试".into())
        }
    }

    /// Grade rows, optionally narrowed to one term. GMIS has no term parameter,
    /// so the page is filtered locally against the term it shows per course.
    pub fn grades(&self, term: Option<&str>) -> Result<Vec<Value>, String> {
        let mut rows = parse_scores(&self.scores)?;
        if let Some(term) = term {
            rows.retain(|row| row["term"] == term);
        }
        Ok(rows)
    }

    /// The grade page has no semester picker; the terms are exactly those the
    /// graded rows carry, newest first. A term with no graded course is not
    /// invented.
    pub fn terms(&self) -> Result<Vec<Value>, String> {
        let mut ids: Vec<String> = parse_scores(&self.scores)?
            .iter()
            .filter_map(|row| row["term"].as_str())
            .filter(|term| !term.is_empty())
            .map(str::to_string)
            .collect();
        ids.sort();
        ids.dedup();
        ids.reverse();
        Ok(ids
            .into_iter()
            .map(|id| json!({"id": id, "name": term_name(&id)}))
            .collect())
    }
}

/// Entry point for a postgraduate account. GMIS answers grades and the terms
/// those grades carry; the remaining academic pages are undergraduate-only,
/// and saying so is better than a parse error from the wrong system.
pub async fn query(account: &Account, query: Query) -> Result<(Value, Option<String>), String> {
    match &query {
        Query::Grades { term } => {
            let client = Client::connect(account).await?;
            let rows = client.grades(term.as_deref())?;
            Ok((json!({"rows": rows}), Some(client.transport.snapshot()?)))
        }
        Query::Terms => {
            let client = Client::connect(account).await?;
            let rows = client.terms()?;
            Ok((json!({"rows": rows}), Some(client.transport.snapshot()?)))
        }
        Query::Exams { .. } => {
            Err("研究生管理系统不提供考试安排，请以学院或研究生院通知为准".into())
        }
        Query::Evaluations { .. } => {
            Err("研究生评教在研究生教学质量评价系统进行，当前版本尚未接入".into())
        }
        Query::RoomOptions | Query::Rooms { .. } => {
            Err("空闲教室查询由本科教务系统提供，研究生账号暂不可用".into())
        }
        Query::Courses { .. } => Err("全校课程查询由本科教务系统提供，研究生账号暂不可用".into()),
        _ => Err("此功能暂不支持研究生账号".into()),
    }
}

/// The OAuth landing and the grade page share a host; a CAS form or the
/// university login shell means the session is not usable.
fn signed_in(page: &Page) -> bool {
    page.url.host_str() == Some("gmis.xjtu.edu.cn")
        && !page.html.contains("name=\"execution\"")
        && !page.html.contains("统一身份认证")
}

fn collapsed(element: &ElementRef) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join("")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Parses the three `table#sample-table-1` blocks in their documented order:
/// 学位课程, 选修课程, 必修环节. Only rows with a course name and a non-empty
/// score are kept, so an ungraded course does not appear as a blank row.
fn parse_scores(html: &str) -> Result<Vec<Value>, String> {
    let doc = Html::parse_document(html);
    let table = Selector::parse("table#sample-table-1")
        .map_err(|_| "研究生成绩页面结构变化，暂时无法读取")?;
    let row = Selector::parse("tr").map_err(|_| "研究生成绩页面结构变化，暂时无法读取")?;
    let cell = Selector::parse("td").map_err(|_| "研究生成绩页面结构变化，暂时无法读取")?;
    let tables: Vec<_> = doc.select(&table).collect();
    if tables.is_empty() {
        return Err("研究生成绩页面结构变化，暂时无法读取".into());
    }
    let mut rows = Vec::new();
    for (index, table) in tables.iter().enumerate() {
        let category = match index {
            0 => "学位课程",
            1 => "选修课程",
            2 => "必修环节",
            _ => "其他",
        };
        for record in table.select(&row).skip(1) {
            let cells: Vec<String> = record.select(&cell).map(|cell| collapsed(&cell)).collect();
            if cells.len() < 4 {
                continue;
            }
            // 必修环节 has five columns and no term: name, credits, result, date,
            // status. The two course tables have seven: name, credits, term,
            // score, date, class state, completion.
            let (name, credits, term, score) = if category == "必修环节" {
                (&cells[0], &cells[1], String::new(), &cells[2])
            } else if cells.len() >= 5 {
                (&cells[0], &cells[1], term_text(&cells[2]), &cells[3])
            } else {
                continue;
            };
            let score = score.trim();
            if name.is_empty() || score.is_empty() {
                continue;
            }
            let numeric: Option<f64> = score.parse().ok();
            rows.push(json!({
                "id": format!("gmis-{}", rows.len()),
                "name": name,
                "code": "",
                "term": term,
                "credits": credits.parse::<f64>().ok(),
                "score": score,
                "gpa": numeric.map(gpa),
                "category": category,
                "passed": numeric.map(|value| value >= 60.0),
            }));
        }
    }
    Ok(rows)
}

/// Converts the page's term label ("2024秋", "2024-2025学年秋季学期") to the
/// app's `YYYY-YYYY-N` form. Unknown labels stay empty instead of guessing.
fn term_text(text: &str) -> String {
    let text = text.trim();
    if text.is_empty() {
        return String::new();
    }
    if let Some(caps) = term_code().captures(text) {
        let start: u32 = caps[1].parse().unwrap_or(0);
        let end: u32 = caps[2].parse().unwrap_or(0);
        if (2000..=2100).contains(&start) && end == start + 1 {
            return format!("{start}-{end}-{}", &caps[3]);
        }
    }
    // A label that already names both years keeps them: 2024-2025学年春季学期
    // is the spring of 2025, i.e. 2024-2025-2.
    if let Some(caps) = term_range().captures(text) {
        let start: u32 = caps[1].parse().unwrap_or(0);
        let end: u32 = caps[2].parse().unwrap_or(0);
        if (2000..=2100).contains(&start) && end == start + 1 {
            return format!("{start}-{end}-{}", if &caps[3] == "秋" { 1 } else { 2 });
        }
    }
    if let Some(caps) = term_range_ordinal().captures(text) {
        let start: u32 = caps[1].parse().unwrap_or(0);
        let end: u32 = caps[2].parse().unwrap_or(0);
        if (2000..=2100).contains(&start) && end == start + 1 {
            let first = matches!(&caps[3], "一" | "1");
            return format!("{start}-{end}-{}", if first { 1 } else { 2 });
        }
    }
    // A single calendar year names the year the term starts in: 2024秋 is the
    // first term of 2024-2025, 2025春 is the second term of 2024-2025.
    if let Some(caps) = term_word().captures(text) {
        let year: u32 = caps[1].parse().unwrap_or(0);
        if (2000..=2100).contains(&year) {
            return if &caps[2] == "秋" {
                format!("{year}-{}-1", year + 1)
            } else {
                format!("{}-{year}-2", year - 1)
            };
        }
    }
    if let Some(caps) = term_ordinal().captures(text) {
        let year: u32 = caps[1].parse().unwrap_or(0);
        if (2000..=2100).contains(&year) {
            let first = matches!(&caps[2], "一" | "1");
            return if first {
                format!("{year}-{}-1", year + 1)
            } else {
                format!("{}-{year}-2", year - 1)
            };
        }
    }
    String::new()
}

fn term_range() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d{4})-(\d{4})[^0-9]{0,16}([春秋])").unwrap())
}

fn term_range_ordinal() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d{4})-(\d{4})[^0-9]{0,16}第([一二12])学期").unwrap())
}

fn term_code() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d{4})-(\d{4})-([1-4])").unwrap())
}

fn term_word() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d{4})(?:-\d{4})?[^0-9]{0,16}([春秋])").unwrap())
}

fn term_ordinal() -> &'static regex::Regex {
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(\d{4})(?:-\d{4})?[^0-9]{0,16}第([一二12])学期").unwrap())
}

fn term_name(id: &str) -> String {
    let parts: Vec<&str> = id.split('-').collect();
    match parts.as_slice() {
        [start, end, "1"] => format!("{start}-{end}学年第一学期"),
        [start, end, "2"] => format!("{start}-{end}学年第二学期"),
        [start, end, "3"] => format!("{start}-{end}学年第三学期"),
        [start, end, "4"] => format!("{start}-{end}学年第四学期"),
        _ => id.to_string(),
    }
}

/// XJTU's score-to-GPA bands, as used by the reference toolbox for graduate
/// grades. GMIS shows no GPA of its own.
fn gpa(score: f64) -> f64 {
    match score {
        s if s >= 95.0 => 4.3,
        s if s >= 90.0 => 4.0,
        s if s >= 85.0 => 3.7,
        s if s >= 81.0 => 3.3,
        s if s >= 78.0 => 3.0,
        s if s >= 75.0 => 2.7,
        s if s >= 72.0 => 2.3,
        s if s >= 68.0 => 2.0,
        s if s >= 64.0 => 1.7,
        s if s >= 60.0 => 1.0,
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = r#"
<table id="sample-table-1">
<tr><th>课程名称</th><th>课程学分</th><th>选修学期</th><th>成绩</th><th>考核日期</th><th>选班状态</th><th>完成状态</th></tr>
<tr><td>自然辩证法概论</td><td>1</td><td>2024秋</td><td>92</td><td>2025-01-19</td><td>已选</td><td>完成</td></tr>
<tr><td>未出成绩</td><td>2</td><td>2024秋</td><td></td><td></td><td></td><td></td></tr>
</table>
<table id="sample-table-1">
<tr><th>课程名称</th><th>课程学分</th><th>选修学期</th><th>成绩</th><th>考核日期</th><th>选班状态</th><th>完成状态</th></tr>
<tr><td>机器学习</td><td>3</td><td>2024-2025学年春季学期</td><td>85</td><td>2025-06-20</td><td>已选</td><td>完成</td></tr>
</table>
<table id="sample-table-1">
<tr><th>环节名称</th><th>环节学分</th><th>成绩</th><th>考核日期</th><th>完成状态</th></tr>
<tr><td>学术活动</td><td>1</td><td>通过</td><td>2025-06-01</td><td>完成</td></tr>
</table>
"#;

    #[test]
    fn parses_three_tables_and_skips_ungraded_rows() {
        let rows = parse_scores(PAGE).unwrap();
        assert_eq!(rows.len(), 3);
        assert_eq!(rows[0]["name"], "自然辩证法概论");
        assert_eq!(rows[0]["term"], "2024-2025-1");
        assert_eq!(rows[0]["credits"], 1.0);
        assert_eq!(rows[0]["gpa"], 4.0);
        assert_eq!(rows[0]["passed"], true);
        assert_eq!(rows[0]["category"], "学位课程");
        assert_eq!(rows[1]["name"], "机器学习");
        assert_eq!(rows[1]["term"], "2024-2025-2");
        assert_eq!(rows[1]["gpa"], 3.7);
        assert_eq!(rows[2]["category"], "必修环节");
        assert_eq!(rows[2]["score"], "通过");
        assert_eq!(rows[2]["gpa"], Value::Null);
        assert_eq!(rows[2]["passed"], Value::Null);
        assert_eq!(rows[2]["term"], "");
        assert_ne!(rows[0]["id"], rows[1]["id"]);
    }

    #[test]
    fn term_labels_are_converted_without_inventing_unknown_ones() {
        assert_eq!(term_text("2024秋"), "2024-2025-1");
        assert_eq!(term_text("2025春"), "2024-2025-2");
        assert_eq!(term_text("2024-2025-1"), "2024-2025-1");
        assert_eq!(term_text("2024-2025学年秋季学期"), "2024-2025-1");
        assert_eq!(term_text("2025-2026学年第一学期"), "2025-2026-1");
        assert_eq!(term_text("2025-2026学年第二学期"), "2025-2026-2");
        assert_eq!(term_text(""), "");
        assert_eq!(term_text("—"), "");
        assert_eq!(term_text("2024夏"), "");
        assert_eq!(term_text("第1学期"), "");
    }

    #[test]
    fn a_page_without_the_score_tables_is_an_error_not_an_empty_list() {
        assert!(parse_scores("<html><body>请先登录</body></html>").is_err());
    }
}
