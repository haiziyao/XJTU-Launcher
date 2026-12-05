//! Graduate teaching evaluation (研究生评教, GSTE) adapter.
//!
//! The service is plain HTTP on the campus network and keeps its own CAS
//! session. The list endpoint returns one row per course; the questionnaire is
//! HTML and is parsed into controls here. Nothing is submitted until the user
//! confirms, and a POST is never retried automatically.
//!
//! Protocol adapted from the reference toolbox's `gste/judge.py`. Field names
//! and the exact HTML shape are not yet verified against a real graduate
//! account; `parse_form` deliberately accepts several common JSP layouts and
//! reports an error instead of guessing when no question can be found.

use crate::launcher::{
    accounts::Account,
    auth,
    network::{self, AccessMode, Transport},
};
use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    sync::Mutex,
    time::{Duration, Instant},
};
use url::Url;
use uuid::Uuid;

const HOST: &str = "http://gste.xjtu.edu.cn";
const LIST: &str = "/app/sshd4Stu/list.do";
const FORM: &str = "/app/student/genForm.do";
const SAVE: &str = "/app/student/saveForm.do";
/// CAS entry for the evaluation service. The service itself is HTTP-only.
pub const LOGIN_URL: &str =
    "https://cas.xjtu.edu.cn/login?TARGET=http%3A%2F%2Fgste.xjtu.edu.cn%2Flogin.do";
pub const LOGIN_EXPIRED: &str = "研究生评教登录已失效，请重新登录校园账号后再试";
const TTL: Duration = Duration::from_secs(15 * 60);

/// The sixteen list fields the questionnaire and submission endpoints carry
/// unchanged.
const PARAMS: [&str; 16] = [
    "assessment",
    "bjid",
    "bjmc",
    "data_jxb_id",
    "data_jxb_js_id",
    "jsbh",
    "jsxm",
    "jxb_sj_ok",
    "kcbh",
    "kcmc",
    "kcywmc",
    "kkdw",
    "lang",
    "skls_duty",
    "termcode",
    "termname",
];

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Params {
    #[serde(default)]
    pub assessment: String,
    #[serde(default)]
    pub bjid: String,
    #[serde(default)]
    pub bjmc: String,
    #[serde(default)]
    pub data_jxb_id: String,
    #[serde(default)]
    pub data_jxb_js_id: String,
    #[serde(default)]
    pub jsbh: String,
    #[serde(default)]
    pub jsxm: String,
    #[serde(default)]
    pub jxb_sj_ok: String,
    #[serde(default)]
    pub kcbh: String,
    #[serde(default)]
    pub kcmc: String,
    #[serde(default)]
    pub kcywmc: String,
    #[serde(default)]
    pub kkdw: String,
    #[serde(default)]
    pub lang: String,
    #[serde(default)]
    pub skls_duty: String,
    #[serde(default)]
    pub termcode: String,
    #[serde(default)]
    pub termname: String,
}

impl Params {
    fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("assessment", self.assessment.clone()),
            ("bjid", self.bjid.clone()),
            ("bjmc", self.bjmc.clone()),
            ("data_jxb_id", self.data_jxb_id.clone()),
            ("data_jxb_js_id", self.data_jxb_js_id.clone()),
            ("jsbh", self.jsbh.clone()),
            ("jsxm", self.jsxm.clone()),
            ("jxb_sj_ok", self.jxb_sj_ok.clone()),
            ("kcbh", self.kcbh.clone()),
            ("kcmc", self.kcmc.clone()),
            ("kcywmc", self.kcywmc.clone()),
            ("kkdw", self.kkdw.clone()),
            ("lang", self.lang.clone()),
            ("skls_duty", self.skls_duty.clone()),
            ("termcode", self.termcode.clone()),
            ("termname", self.termname.clone()),
        ]
    }

    fn validate(&self) -> Result<(), String> {
        for (name, value) in self.pairs() {
            if value.chars().count() > 1024 {
                return Err(format!("评教参数 {name} 过长"));
            }
        }
        if self.data_jxb_id.is_empty() || self.kcbh.is_empty() || self.kcmc.is_empty() {
            return Err("评教参数不完整，请刷新列表后重新选择".into());
        }
        Ok(())
    }

    /// The same class/teacher row. A course can carry several assessments when
    /// more than one teacher teaches it, so the teacher assignment id is part
    /// of the identity when the list provides one.
    fn same(&self, other: &Params) -> bool {
        self.data_jxb_id == other.data_jxb_id
            && self.kcbh == other.kcbh
            && (self.data_jxb_js_id.is_empty() || self.data_jxb_js_id == other.data_jxb_js_id)
    }

    fn is_finished(&self) -> bool {
        matches!(
            self.assessment.trim().to_ascii_lowercase().as_str(),
            "already" | "1" | "true" | "yes" | "finished" | "已评"
        )
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assessment {
    #[serde(flatten)]
    pub params: Params,
    pub finished: bool,
}

impl Assessment {
    fn from_row(row: &Value) -> Result<Self, String> {
        let params = Params {
            assessment: field(row, "assessment"),
            bjid: field(row, "bjid"),
            bjmc: field(row, "bjmc"),
            data_jxb_id: field(row, "data_jxb_id"),
            data_jxb_js_id: field(row, "data_jxb_js_id"),
            jsbh: field(row, "jsbh"),
            jsxm: field(row, "jsxm"),
            jxb_sj_ok: field(row, "jxb_sj_ok"),
            kcbh: field(row, "kcbh"),
            kcmc: field(row, "kcmc"),
            kcywmc: field(row, "kcywmc"),
            kkdw: field(row, "kkdw"),
            lang: field(row, "lang"),
            skls_duty: field(row, "skls_duty"),
            termcode: field(row, "termcode"),
            termname: field(row, "termname"),
        };
        if params.data_jxb_id.is_empty() {
            return Err("研究生评教列表缺少课程标识".into());
        }
        if params.kcbh.is_empty() || params.kcmc.is_empty() {
            return Err("研究生评教列表缺少课程信息".into());
        }
        Ok(Self {
            finished: params.is_finished(),
            params,
        })
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionItem {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    pub name: String,
    /// The question text (the reference implementation calls this `view`).
    pub view: String,
    /// `radio`, `checkbox`, `select`, `text` or `textarea`.
    pub kind: String,
    pub required: bool,
    pub value: String,
    pub options: Vec<OptionItem>,
}

#[derive(Clone)]
struct HiddenField {
    name: String,
    value: String,
}

#[derive(Clone)]
struct ParsedForm {
    questions: Vec<Question>,
    hidden: Vec<HiddenField>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub id: String,
    pub account_id: String,
    pub expires_in_seconds: u64,
    pub course: String,
    pub teacher: String,
    pub term: String,
    pub assessment: String,
    pub questions: Vec<Question>,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AnswerInput {
    pub name: String,
    pub value: String,
}

/// The frontend echoes the preview id and the answers the user chose. Hidden
/// form fields and the sixteen carried parameters stay on the server.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Submission {
    pub id: String,
    #[serde(default)]
    pub answers: Vec<AnswerInput>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// `preview`, `submitted`, `failed` or `unknown`.
    pub status: &'static str,
    pub message: String,
    pub course: String,
    pub teacher: String,
}

#[derive(Clone)]
struct Draft {
    created: Instant,
    account_id: String,
    generation: u64,
    params: Params,
    questions: Vec<Question>,
    hidden: Vec<HiddenField>,
}

#[derive(Default)]
pub struct Manager {
    drafts: Mutex<HashMap<String, Draft>>,
}

impl Manager {
    /// Reads the questionnaire and keeps the exact submission in memory. No
    /// POST happens here; the caller gets a preview id for `submit`.
    pub async fn preview(
        &self,
        account: Account,
        generation: u64,
        params: Params,
    ) -> Result<(Preview, String), String> {
        params.validate()?;
        if params.is_finished() {
            return Err("该课程已评教".into());
        }
        let transport = transport(&account)?;
        let available = list_with(&transport, account.mode).await?;
        let row = available
            .iter()
            .find(|row| row.params.same(&params))
            .ok_or("该课程已结束或评教已关闭，请刷新列表")?;
        if row.finished {
            return Err("该课程已评教".into());
        }
        let url = form_url(&params)?;
        let response = transport
            .client
            .get(Transport::address(&url, account.mode)?)
            .header("Referer", format!("{HOST}{LIST}"))
            .send()
            .await
            .map_err(|_| "无法读取研究生评教问卷，请检查校园网络")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(LOGIN_EXPIRED.into());
        }
        if !status.is_success() {
            return Err(format!(
                "研究生评教问卷暂不可用（HTTP {}）",
                status.as_u16()
            ));
        }
        let bytes = network::limited_bytes(response, 8 * 1024 * 1024).await?;
        let html = String::from_utf8_lossy(&bytes).into_owned();
        if looks_like_login(&html) {
            return Err(LOGIN_EXPIRED.into());
        }
        let parsed = parse_form(&html)?;
        if parsed.questions.is_empty() {
            return Err("问卷没有可识别的题目，页面结构可能变化，请到学校网页评教".into());
        }
        let cookies = transport.snapshot()?;
        let id = Uuid::new_v4().to_string();
        let preview = Preview {
            id: id.clone(),
            account_id: account.id.clone(),
            expires_in_seconds: TTL.as_secs(),
            course: params.kcmc.clone(),
            teacher: params.jsxm.clone(),
            term: params.termname.clone(),
            assessment: params.assessment.clone(),
            questions: parsed.questions.clone(),
        };
        let draft = Draft {
            created: Instant::now(),
            account_id: account.id.clone(),
            generation,
            params,
            questions: parsed.questions,
            hidden: parsed.hidden,
        };
        let mut drafts = self.drafts.lock().map_err(|_| "评教预览正在使用")?;
        drafts.retain(|_, draft| draft.created.elapsed() < TTL);
        if drafts.len() >= 8 {
            return Err("评教预览过多，请稍后重新生成".into());
        }
        drafts.insert(id, draft);
        Ok((preview, cookies))
    }

    /// `confirm = false` only re-checks the answers and returns a preview
    /// outcome. Confirming removes the draft before the POST so the same
    /// preview can never be submitted twice, and a network failure is reported
    /// as unknown instead of being retried.
    pub async fn submit(
        &self,
        account: Account,
        generation: u64,
        preview: Submission,
        confirm: bool,
    ) -> Result<(Outcome, Option<String>), String> {
        let draft = {
            let drafts = self.drafts.lock().map_err(|_| "评教预览正在使用")?;
            drafts
                .get(&preview.id)
                .cloned()
                .ok_or("评教预览不存在、已提交或已取消，请重新预览")?
        };
        validate_draft(&draft, &account.id, generation)?;
        let fields = build_form(&draft, &preview.answers)?;
        if !confirm {
            return Ok((
                Outcome {
                    status: "preview",
                    message: "确认后才会向学校提交评教".into(),
                    course: draft.params.kcmc.clone(),
                    teacher: draft.params.jsxm.clone(),
                },
                None,
            ));
        }
        let transport = transport(&account)?;
        let still_open = list_with(&transport, account.mode).await?;
        let open = still_open
            .iter()
            .any(|row| row.params.same(&draft.params) && !row.finished);
        if !open {
            return Err("该课程已评教或评教已关闭，请刷新列表".into());
        }
        let save = Transport::address(&endpoint(SAVE)?, account.mode)?;
        let referer = form_url(&draft.params)
            .map(|url| url.to_string())
            .unwrap_or_else(|_| format!("{HOST}{LIST}"));
        // Remove the draft immediately before the POST. A confirmed preview can
        // never be submitted twice, and earlier failures leave it usable.
        {
            let mut drafts = self.drafts.lock().map_err(|_| "评教预览正在使用")?;
            if drafts.remove(&preview.id).is_none() {
                return Err("评教预览不存在、已提交或已取消，请重新预览".into());
            }
        }
        let response = transport
            .client
            .post(save)
            .header("Referer", referer)
            .form(&fields)
            .send()
            .await;
        let cookies = transport.snapshot().ok();
        let outcome = match response {
            Ok(response) => {
                let status = response.status();
                let body = network::limited_bytes(response, 2 * 1024 * 1024).await.ok();
                let value = body.and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                if status.is_success() {
                    match value {
                        Some(value) if accepted(&value) => Outcome {
                            status: "submitted",
                            message: response_message(&value)
                                .unwrap_or_else(|| "学校已确认提交成功".into()),
                            course: draft.params.kcmc.clone(),
                            teacher: draft.params.jsxm.clone(),
                        },
                        Some(value) => Outcome {
                            status: "failed",
                            message: response_message(&value)
                                .unwrap_or_else(|| "学校未接受此评教，请核对答案与开放时间".into()),
                            course: draft.params.kcmc.clone(),
                            teacher: draft.params.jsxm.clone(),
                        },
                        None => Outcome {
                            status: "unknown",
                            message: "未能确认学校是否收到，请刷新列表核对；不会自动重试".into(),
                            course: draft.params.kcmc.clone(),
                            teacher: draft.params.jsxm.clone(),
                        },
                    }
                } else if status.is_client_error() {
                    Outcome {
                        status: "failed",
                        message: value
                            .as_ref()
                            .and_then(response_message)
                            .unwrap_or_else(|| {
                                format!("学校拒绝了此评教（HTTP {}）", status.as_u16())
                            }),
                        course: draft.params.kcmc.clone(),
                        teacher: draft.params.jsxm.clone(),
                    }
                } else {
                    Outcome {
                        status: "unknown",
                        message: "未能确认学校是否收到，请刷新列表核对；不会自动重试".into(),
                        course: draft.params.kcmc.clone(),
                        teacher: draft.params.jsxm.clone(),
                    }
                }
            }
            Err(_) => Outcome {
                status: "unknown",
                message: "未能确认学校是否收到，请刷新列表核对；不会自动重试".into(),
                course: draft.params.kcmc.clone(),
                teacher: draft.params.jsxm.clone(),
            },
        };
        Ok((outcome, cookies))
    }

    pub fn cancel(&self, id: &str) -> Result<(), String> {
        self.drafts
            .lock()
            .map_err(|_| "评教预览正在使用")?
            .remove(id);
        Ok(())
    }
}

/// Current evaluation rows, including the ones already submitted.
pub async fn list(account: Account) -> Result<Vec<Assessment>, String> {
    let transport = transport(&account)?;
    list_with(&transport, account.mode).await
}

/// Establishes a GSTE session through CAS and returns its cookie jar. The
/// caller stores it under `sites["gste"]`; `list`/`preview` prefer that jar
/// over the account's main session.
pub async fn login(account: &Account, visitor: &str) -> Result<String, String> {
    if account.degree != "postgraduate" {
        return Err("研究生评教仅支持研究生账号".into());
    }
    let password = account
        .password
        .as_ref()
        .ok_or("研究生评教需要已保存的校园密码，请重新登录校园账号并勾选保存密码")?;
    let (transport, page) = auth::service_login_landing(
        LOGIN_URL,
        account.mode,
        Some(&account.cookies),
        &account.username,
        &password.0,
        visitor,
    )
    .await
    .map_err(|error| format!("研究生评教登录失败：{error}"))?;
    if page.url.host_str() == Some("login.xjtu.edu.cn")
        || page.url.host_str() == Some("cas.xjtu.edu.cn")
    {
        return Err("研究生评教登录未完成，请稍后重试或在学校网页登录".into());
    }
    transport.snapshot()
}

fn transport(account: &Account) -> Result<Transport, String> {
    if account.degree != "postgraduate" {
        return Err("研究生评教仅支持研究生账号".into());
    }
    let cookies = account
        .sites
        .get("gste")
        .and_then(|site| site.cookies.as_deref())
        .filter(|cookies| !cookies.is_empty())
        .unwrap_or(account.cookies.as_str());
    Transport::new(Some(cookies))
}

async fn list_with(transport: &Transport, mode: AccessMode) -> Result<Vec<Assessment>, String> {
    let url = endpoint(LIST)?;
    let response = transport
        .client
        .get(Transport::address(&url, mode)?)
        .header("Referer", format!("{HOST}/"))
        .send()
        .await
        .map_err(|_| "无法连接研究生评教系统，请检查校园网络")?;
    let status = response.status();
    if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
        return Err(LOGIN_EXPIRED.into());
    }
    if !status.is_success() {
        return Err(format!(
            "研究生评教系统暂不可用（HTTP {}）",
            status.as_u16()
        ));
    }
    let bytes = network::limited_bytes(response, 4 * 1024 * 1024).await?;
    let text = String::from_utf8_lossy(&bytes);
    let trimmed = text.trim_start_matches('\u{feff}').trim_start();
    if trimmed.starts_with('<') {
        return Err(if looks_like_login(trimmed) {
            LOGIN_EXPIRED.into()
        } else {
            "研究生评教系统返回了无法识别的页面".into()
        });
    }
    let value: Value = serde_json::from_str(trimmed)
        .map_err(|_| "研究生评教系统返回了无法识别的数据，请重新登录后重试".to_string())?;
    let rows = rows_of(&value).ok_or("研究生评教列表格式变化，暂时无法读取")?;
    let mut result = Vec::new();
    for row in rows {
        result.push(Assessment::from_row(row)?);
    }
    Ok(result)
}

fn rows_of(value: &Value) -> Option<&[Value]> {
    if let Some(rows) = value.as_array() {
        return Some(rows.as_slice());
    }
    for key in ["rows", "data", "list", "object"] {
        if let Some(rows) = value.get(key).and_then(Value::as_array) {
            return Some(rows.as_slice());
        }
    }
    value
        .get("data")
        .and_then(Value::as_object)
        .and_then(|data| {
            ["rows", "list"]
                .iter()
                .find_map(|key| data.get(*key).and_then(Value::as_array))
        })
        .map(Vec::as_slice)
}

fn endpoint(path: &str) -> Result<Url, String> {
    if !path.starts_with("/app/") || path.contains("..") {
        return Err("研究生评教接口路径无效".into());
    }
    Url::parse(&format!("{HOST}{path}")).map_err(|_| "研究生评教接口地址无效".into())
}

fn form_url(params: &Params) -> Result<Url, String> {
    let base = endpoint(FORM)?;
    let pairs = params.pairs();
    Url::parse_with_params(
        base.as_str(),
        pairs.iter().map(|(name, value)| (*name, value.as_str())),
    )
    .map_err(|_| "研究生评教问卷地址无效".into())
}

fn field(value: &Value, name: &str) -> String {
    match value.get(name) {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        Some(Value::Bool(flag)) => flag.to_string(),
        _ => String::new(),
    }
}

fn accepted(value: &Value) -> bool {
    if let Some(ok) = value.get("ok") {
        return match ok {
            Value::Bool(flag) => *flag,
            Value::Number(number) => number.as_i64().is_some_and(|number| number != 0),
            Value::String(text) => matches!(
                text.trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes" | "success" | "ok"
            ),
            _ => false,
        };
    }
    match value.get("code") {
        Some(Value::Number(number)) => matches!(number.as_i64(), Some(0) | Some(200)),
        Some(Value::String(text)) => matches!(text.trim(), "0" | "200" | "success" | "ok"),
        _ => false,
    }
}

fn response_message(value: &Value) -> Option<String> {
    ["msg", "message", "info", "errmsg"]
        .iter()
        .find_map(|key| value.get(*key).and_then(Value::as_str))
        .map(str::trim)
        .filter(|message| !message.is_empty())
        .map(|message| message.chars().take(500).collect())
}

fn looks_like_login(html: &str) -> bool {
    let lower = html.to_ascii_lowercase();
    lower.contains("name=\"execution\"")
        || lower.contains("name='execution'")
        || lower.contains("cas/login")
        || lower.contains("统一身份认证")
}

fn validate_draft(draft: &Draft, account_id: &str, generation: u64) -> Result<(), String> {
    if draft.created.elapsed() >= TTL {
        return Err("评教预览已过期，请重新预览".into());
    }
    if draft.account_id != account_id || draft.generation != generation {
        return Err("账号或会话已变化，请重新生成评教预览".into());
    }
    Ok(())
}

fn build_form(draft: &Draft, answers: &[AnswerInput]) -> Result<Vec<(String, String)>, String> {
    if answers.len() > 1000 {
        return Err("评教答案过多".into());
    }
    let question_names: HashSet<&str> = draft
        .questions
        .iter()
        .map(|question| question.name.as_str())
        .collect();
    let mut fields: Vec<(String, String)> = draft
        .params
        .pairs()
        .into_iter()
        .map(|(name, value)| (name.to_string(), value))
        .collect();
    let mut used: HashSet<String> = fields.iter().map(|(name, _)| name.clone()).collect();
    for hidden in &draft.hidden {
        if question_names.contains(hidden.name.as_str()) || is_param(&hidden.name) {
            continue;
        }
        if used.insert(hidden.name.clone()) {
            fields.push((hidden.name.clone(), hidden.value.clone()));
        }
    }
    let mut by_name: HashMap<&str, Vec<String>> = HashMap::new();
    for answer in answers {
        let name = answer.name.trim();
        if name.is_empty()
            || name.len() > 256
            || answer.value.chars().count() > 4000
            || is_param(name)
        {
            return Err("评教答案格式无效".into());
        }
        by_name.entry(name).or_default().push(answer.value.clone());
    }
    for question in &draft.questions {
        let provided = by_name.remove(question.name.as_str()).unwrap_or_default();
        let values = if provided.is_empty() {
            default_values(question)
        } else {
            provided
        };
        match question.kind.as_str() {
            "radio" | "select" => {
                if values.len() > 1 {
                    return Err("单选题只能有一个答案".into());
                }
                if let Some(value) = values.first() {
                    if !question.options.iter().any(|option| &option.value == value) {
                        return Err("评教答案不在题目选项中".into());
                    }
                    fields.push((question.name.clone(), value.clone()));
                } else if question.required {
                    return Err(format!("必填题「{}」未作答", question.view));
                }
            }
            "checkbox" => {
                if question.required && values.is_empty() {
                    return Err(format!("必填题「{}」未作答", question.view));
                }
                for value in values {
                    if !question.options.iter().any(|option| option.value == value) {
                        return Err("评教答案不在题目选项中".into());
                    }
                    fields.push((question.name.clone(), value));
                }
            }
            "text" | "textarea" => {
                if values.len() > 1 {
                    return Err("文本题只能有一个答案".into());
                }
                let value = values
                    .first()
                    .map(|value| value.trim().to_string())
                    .unwrap_or_default();
                if value.chars().count() > 4000 {
                    return Err("评教文字意见过长".into());
                }
                if value.is_empty() && question.required {
                    return Err(format!("必填题「{}」未作答", question.view));
                }
                if !value.is_empty() {
                    fields.push((question.name.clone(), value));
                }
            }
            _ => return Err("问卷包含尚未适配的题型，请到学校网页填写".into()),
        }
    }
    if !by_name.is_empty() {
        return Err("评教答案包含问卷中不存在的题目".into());
    }
    Ok(fields)
}

fn default_values(question: &Question) -> Vec<String> {
    match question.kind.as_str() {
        "checkbox" => question
            .options
            .iter()
            .filter(|option| option.selected)
            .map(|option| option.value.clone())
            .collect(),
        "radio" | "select" => {
            if question.value.is_empty() {
                Vec::new()
            } else {
                vec![question.value.clone()]
            }
        }
        _ => {
            if question.value.trim().is_empty() {
                Vec::new()
            } else {
                vec![question.value.clone()]
            }
        }
    }
}

fn is_param(name: &str) -> bool {
    PARAMS.contains(&name)
}

fn parse_form(html: &str) -> Result<ParsedForm, String> {
    let doc = Html::parse_document(html);
    let controls = Selector::parse("input[name], textarea[name], select[name]")
        .map_err(|_| "问卷解析器不可用")?;
    let labels = Selector::parse("label[for]").map_err(|_| "问卷解析器不可用")?;
    let mut questions: Vec<Question> = Vec::new();
    let mut index: HashMap<String, usize> = HashMap::new();
    let mut hidden: Vec<HiddenField> = Vec::new();
    let mut hidden_names: HashSet<String> = HashSet::new();
    let mut count = 0usize;
    for element in doc.select(&controls) {
        count += 1;
        if count > 500 {
            return Err("问卷控件过多，无法解析".into());
        }
        let name = element.attr("name").unwrap_or("").trim().to_string();
        if name.is_empty() || name.len() > 256 || is_param(&name) {
            continue;
        }
        let tag = element.value().name();
        if tag == "input" {
            let kind = element
                .attr("type")
                .unwrap_or("text")
                .trim()
                .to_ascii_lowercase();
            if matches!(
                kind.as_str(),
                "submit" | "reset" | "button" | "image" | "file" | "password"
            ) {
                continue;
            }
            if kind == "hidden"
                || (hidden_style(&element) && !matches!(kind.as_str(), "radio" | "checkbox"))
            {
                let value = element.attr("value").unwrap_or("").to_string();
                push_hidden(&mut hidden, &mut hidden_names, name, value);
                continue;
            }
            if matches!(kind.as_str(), "radio" | "checkbox") {
                let value = element.attr("value").unwrap_or("").trim().to_string();
                if value.is_empty() {
                    continue;
                }
                let selected = element.attr("checked").is_some();
                let required = required_control(&element);
                let option = OptionItem {
                    value: value.clone(),
                    label: option_text(&doc, &labels, &element).unwrap_or_else(|| value.clone()),
                    selected,
                };
                if let Some(&position) = index.get(&name) {
                    let question = &mut questions[position];
                    if question.kind != kind {
                        return Err("问卷存在同名但类型不同的控件".into());
                    }
                    question.required |= required;
                    if selected && question.value.is_empty() {
                        question.value = value;
                    }
                    if !question
                        .options
                        .iter()
                        .any(|existing| existing.value == option.value)
                    {
                        question.options.push(option);
                    }
                    if question.options.len() > 200 {
                        return Err("问卷选项过多，无法解析".into());
                    }
                } else {
                    let view = context_title(&doc, &labels, &element);
                    let id = element
                        .attr("id")
                        .map(str::trim)
                        .filter(|id| !id.is_empty())
                        .map(str::to_string)
                        .unwrap_or_else(|| name.clone());
                    let mut question = Question {
                        id,
                        name: name.clone(),
                        view: if view.is_empty() {
                            name.clone()
                        } else {
                            view.clone()
                        },
                        kind: kind.clone(),
                        required: required || looks_required(&view),
                        value: String::new(),
                        options: Vec::new(),
                    };
                    if selected {
                        question.value = value;
                    }
                    question.options.push(option);
                    index.insert(name, questions.len());
                    questions.push(question);
                }
                continue;
            }
            let view = input_view(&doc, &labels, &element);
            if index.contains_key(&name) {
                return Err("问卷存在重复题号".into());
            }
            let value = element.attr("value").unwrap_or("").to_string();
            let required = required_control(&element) || looks_required(&view);
            let id = element
                .attr("id")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            index.insert(name.clone(), questions.len());
            questions.push(Question {
                id,
                name,
                view: if view.is_empty() {
                    "填空题".into()
                } else {
                    view
                },
                kind: "text".into(),
                required,
                value,
                options: Vec::new(),
            });
            continue;
        }
        if tag == "textarea" {
            if index.contains_key(&name) {
                return Err("问卷存在重复题号".into());
            }
            let view = input_view(&doc, &labels, &element);
            let value = element.text().collect::<String>().trim().to_string();
            let required = required_control(&element) || looks_required(&view);
            let id = element
                .attr("id")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            index.insert(name.clone(), questions.len());
            questions.push(Question {
                id,
                name,
                view: if view.is_empty() {
                    "文字意见".into()
                } else {
                    view
                },
                kind: "textarea".into(),
                required,
                value,
                options: Vec::new(),
            });
            continue;
        }
        if tag == "select" {
            if index.contains_key(&name) {
                return Err("问卷存在重复题号".into());
            }
            let view = input_view(&doc, &labels, &element);
            let mut options = Vec::new();
            if let Ok(option_selector) = Selector::parse("option") {
                for option in element.select(&option_selector) {
                    let value = option.attr("value").unwrap_or("").trim().to_string();
                    let label = normalize(&option.text().collect::<String>());
                    if value.is_empty() && label.is_empty() {
                        continue;
                    }
                    let item = OptionItem {
                        value: if value.is_empty() {
                            label.clone()
                        } else {
                            value
                        },
                        label: if label.is_empty() {
                            option.attr("value").unwrap_or("").to_string()
                        } else {
                            label
                        },
                        selected: option.attr("selected").is_some(),
                    };
                    if !options
                        .iter()
                        .any(|existing: &OptionItem| existing.value == item.value)
                    {
                        options.push(item);
                    }
                }
            }
            if options.len() > 200 {
                return Err("问卷选项过多，无法解析".into());
            }
            let value = options
                .iter()
                .find(|option| option.selected)
                .map(|option| option.value.clone())
                .unwrap_or_default();
            let required = required_control(&element) || looks_required(&view);
            let id = element
                .attr("id")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            index.insert(name.clone(), questions.len());
            questions.push(Question {
                id,
                name,
                view: if view.is_empty() {
                    "选择题".into()
                } else {
                    view
                },
                kind: "select".into(),
                required,
                value,
                options,
            });
            continue;
        }
    }
    if questions.len() > 200 {
        return Err("问卷题目过多，无法解析".into());
    }
    Ok(ParsedForm { questions, hidden })
}

fn push_hidden(
    hidden: &mut Vec<HiddenField>,
    names: &mut HashSet<String>,
    name: String,
    value: String,
) {
    if names.insert(name.clone()) {
        hidden.push(HiddenField { name, value });
    }
}

fn hidden_style(element: &ElementRef) -> bool {
    element.attr("hidden").is_some()
        || element.attr("aria-hidden") == Some("true")
        || element.attr("style").is_some_and(|style| {
            let style = style.to_ascii_lowercase().replace(' ', "");
            style.contains("display:none") || style.contains("visibility:hidden")
        })
}

fn required_control(element: &ElementRef) -> bool {
    let flag = |value: Option<&str>| {
        value.is_some_and(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "required" | "true" | "1" | "yes" | "on"
            )
        })
    };
    element.attr("required").is_some()
        || flag(element.attr("aria-required"))
        || flag(element.attr("data-required"))
        || flag(element.attr("validate"))
        || flag(element.attr("rule"))
        || element.attr("class").is_some_and(|class| {
            class.split_whitespace().any(|token| {
                matches!(
                    token.to_ascii_lowercase().as_str(),
                    "required" | "must" | "is-required" | "required-field"
                )
            })
        })
}

fn looks_required(view: &str) -> bool {
    view.contains('*') || view.contains('＊') || view.contains("必填")
}

fn input_view(doc: &Html, labels: &Selector, element: &ElementRef) -> String {
    if let Some(label) = element
        .attr("aria-label")
        .map(str::trim)
        .filter(|label| !label.is_empty() && label.chars().count() <= 400)
    {
        return label.to_string();
    }
    if let Some(id) = element.attr("id").filter(|id| !id.is_empty()) {
        for candidate in doc.select(labels) {
            if candidate.attr("for") == Some(id) {
                let text = normalize(&candidate.text().collect::<String>());
                if !text.is_empty() && text.chars().count() <= 400 {
                    return text;
                }
            }
        }
    }
    let mut current = *element;
    for _ in 0..3 {
        let Some(parent) = current.parent() else {
            break;
        };
        let Some(parent) = ElementRef::wrap(parent) else {
            break;
        };
        if parent.value().name() == "label" {
            let text = normalize(&parent.text().collect::<String>());
            if !text.is_empty() && text.chars().count() <= 400 {
                return text;
            }
        }
        current = parent;
    }
    context_title(doc, labels, element)
}

fn context_title(doc: &Html, labels: &Selector, element: &ElementRef) -> String {
    let own = normalize(&element.text().collect::<String>());
    let mut current = *element;
    for _ in 0..8 {
        let Some(parent) = current.parent() else {
            break;
        };
        let Some(parent) = ElementRef::wrap(parent) else {
            break;
        };
        if matches!(
            parent.value().name(),
            "tr" | "li" | "fieldset" | "p" | "div" | "td" | "th" | "section" | "table"
        ) {
            let mut text = normalize(&parent.text().collect::<String>());
            if !own.is_empty() {
                text = text.replacen(own.as_str(), " ", 1);
            }
            if !text.is_empty() && text.chars().count() <= 400 {
                let option_labels = scope_labels(doc, labels, &parent);
                let first = option_labels
                    .iter()
                    .filter_map(|label| text.find(label.as_str()))
                    .min();
                let candidate = match first {
                    Some(0) => String::new(),
                    Some(index) => normalize(&text[..index]),
                    None => text,
                };
                let candidate = normalize(&candidate);
                if !candidate.is_empty() {
                    return candidate;
                }
            }
        }
        current = parent;
    }
    String::new()
}

fn scope_labels(doc: &Html, labels: &Selector, scope: &ElementRef) -> Vec<String> {
    let mut result = Vec::new();
    if let Ok(selector) = Selector::parse("input[type=radio][name], input[type=checkbox][name]") {
        for input in scope.select(&selector) {
            if let Some(text) = option_text(doc, labels, &input)
                && !result.contains(&text)
            {
                result.push(text);
            }
        }
    }
    if let (Ok(select_selector), Ok(option_selector)) =
        (Selector::parse("select[name]"), Selector::parse("option"))
    {
        for select in scope.select(&select_selector) {
            for option in select.select(&option_selector) {
                let text = normalize(&option.text().collect::<String>());
                if !text.is_empty() && !result.contains(&text) {
                    result.push(text);
                }
            }
        }
    }
    result
}

fn option_text(doc: &Html, labels: &Selector, element: &ElementRef) -> Option<String> {
    if let Some(id) = element.attr("id").filter(|id| !id.is_empty()) {
        for candidate in doc.select(labels) {
            if candidate.attr("for") == Some(id) {
                let text = normalize(&candidate.text().collect::<String>());
                if !text.is_empty() && text.chars().count() <= 200 {
                    return Some(text);
                }
            }
        }
    }
    let mut current = *element;
    for _ in 0..3 {
        let Some(parent) = current.parent() else {
            break;
        };
        let Some(parent) = ElementRef::wrap(parent) else {
            break;
        };
        if parent.value().name() == "label" {
            let text = normalize(&parent.text().collect::<String>());
            if !text.is_empty() && text.chars().count() <= 200 {
                return Some(text);
            }
        }
        current = parent;
    }
    let next = element.next_sibling();
    let label = next
        .and_then(ElementRef::wrap)
        .filter(|next| {
            matches!(
                next.value().name(),
                "label" | "span" | "b" | "em" | "strong" | "font"
            )
        })
        .map(|next| normalize(&next.text().collect::<String>()));
    if let Some(text) = label.filter(|text| !text.is_empty() && text.chars().count() <= 200) {
        return Some(text);
    }
    let text = next.and_then(|node| match node.value() {
        scraper::node::Node::Text(text) => Some(normalize(&text.text)),
        _ => None,
    });
    if let Some(text) = text.filter(|text| !text.is_empty() && text.chars().count() <= 200) {
        return Some(text);
    }
    None
}

fn normalize(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Params {
        Params {
            assessment: "allow".into(),
            data_jxb_id: "J1".into(),
            kcbh: "K1".into(),
            kcmc: "测试课程".into(),
            jsxm: "张老师".into(),
            termname: "2025-2026学年第一学期".into(),
            ..Params::default()
        }
    }

    const FORM: &str = r#"
<form action="/app/student/saveForm.do" method="post">
  <input type="hidden" name="assessment" value="allow">
  <input type="hidden" name="token" value="abc">
  <input type="hidden" name="data_jxb_id" value="J1">
  <table>
    <tr><td class="title">1. 教学态度 *</td><td>
      <label><input type="radio" name="q1" value="1" checked id="q1_1"> 非常满意</label>
      <label><input type="radio" name="q1" value="2" id="q1_2"> 满意</label>
    </td></tr>
    <tr><td>2. 课程建议</td><td><textarea name="q2" required>已有建议</textarea></td></tr>
    <tr><td>3. 收获</td><td><select name="q3">
      <option value="A">A 很大</option>
      <option value="B" selected>B 一般</option>
    </select></td></tr>
    <tr><td>4. 其他</td><td>
      <input type="checkbox" name="q4" value="x" checked> 选项X
      <input type="checkbox" name="q4" value="y"> 选项Y
    </td></tr>
  </table>
</form>
"#;

    fn draft() -> Draft {
        let parsed = parse_form(FORM).unwrap();
        Draft {
            created: Instant::now(),
            account_id: "account".into(),
            generation: 7,
            params: params(),
            questions: parsed.questions,
            hidden: parsed.hidden,
        }
    }

    #[test]
    fn list_rows_keep_the_sixteen_fields_and_the_finished_state() {
        let row = serde_json::json!({
            "assessment": "already",
            "bjid": "B1",
            "bjmc": "班级",
            "data_jxb_id": "J1",
            "data_jxb_js_id": "T1",
            "jsbh": "001",
            "jsxm": "张老师",
            "jxb_sj_ok": "1",
            "kcbh": "K1",
            "kcmc": "测试课程",
            "kcywmc": "Test Course",
            "kkdw": "学院",
            "lang": "zh",
            "skls_duty": "主讲",
            "termcode": "2025-2026-1",
            "termname": "2025-2026学年第一学期"
        });
        let assessment = Assessment::from_row(&row).unwrap();
        assert!(assessment.finished);
        assert_eq!(assessment.params.kcmc, "测试课程");
        assert_eq!(assessment.params.data_jxb_js_id, "T1");
        assert!(Assessment::from_row(&serde_json::json!({"kcbh":"K1"})).is_err());
    }

    #[test]
    fn questionnaire_html_is_parsed_into_controls_and_labels() {
        let parsed = parse_form(FORM).unwrap();
        assert_eq!(parsed.questions.len(), 4);
        assert_eq!(parsed.hidden.len(), 1);
        assert_eq!(parsed.hidden[0].name, "token");
        assert_eq!(parsed.hidden[0].value, "abc");
        let by_name = |name: &str| {
            parsed
                .questions
                .iter()
                .find(|question| question.name == name)
                .unwrap()
                .clone()
        };
        let q1 = by_name("q1");
        assert_eq!(q1.kind, "radio");
        assert!(q1.required);
        assert!(q1.view.contains("教学态度"));
        assert_eq!(q1.value, "1");
        assert_eq!(q1.options.len(), 2);
        assert_eq!(q1.options[0].label, "非常满意");
        assert!(q1.options[0].selected);
        let q2 = by_name("q2");
        assert_eq!(q2.kind, "textarea");
        assert!(q2.required);
        assert!(q2.view.contains("课程建议"), "view={:?}", q2.view);
        assert_eq!(q2.value, "已有建议");
        let q3 = by_name("q3");
        assert_eq!(q3.kind, "select");
        assert_eq!(q3.value, "B");
        assert_eq!(q3.options.len(), 2);
        let q4 = by_name("q4");
        assert_eq!(q4.kind, "checkbox");
        assert_eq!(q4.options.len(), 2);
        assert_eq!(q4.options[1].label, "选项Y");
        assert!(q4.options[0].selected);
    }

    #[test]
    fn submission_uses_defaults_and_rejects_invalid_answers() {
        let draft = draft();
        let answers = vec![
            AnswerInput {
                name: "q1".into(),
                value: "2".into(),
            },
            AnswerInput {
                name: "q2".into(),
                value: "建议".into(),
            },
            AnswerInput {
                name: "q4".into(),
                value: "x".into(),
            },
            AnswerInput {
                name: "q4".into(),
                value: "y".into(),
            },
        ];
        let fields = build_form(&draft, &answers).unwrap();
        assert!(fields.contains(&("q1".into(), "2".into())));
        assert!(fields.contains(&("q2".into(), "建议".into())));
        // q3 was not sent, so the selected option from the page is used.
        assert!(fields.contains(&("q3".into(), "B".into())));
        assert!(fields.contains(&("q4".into(), "x".into())));
        assert!(fields.contains(&("q4".into(), "y".into())));
        assert!(fields.contains(&("token".into(), "abc".into())));
        assert!(fields.contains(&("data_jxb_id".into(), "J1".into())));

        // A required text question cannot be left blank. An explicit empty
        // answer overrides the page's default and must be rejected.
        let missing = vec![
            AnswerInput {
                name: "q1".into(),
                value: "2".into(),
            },
            AnswerInput {
                name: "q2".into(),
                value: "   ".into(),
            },
        ];
        assert!(build_form(&draft, &missing).is_err());
        // Unknown question names and values outside the options are refused.
        assert!(
            build_form(
                &draft,
                &[AnswerInput {
                    name: "unknown".into(),
                    value: "x".into(),
                }]
            )
            .is_err()
        );
        assert!(
            build_form(
                &draft,
                &[
                    AnswerInput {
                        name: "q1".into(),
                        value: "9".into()
                    },
                    AnswerInput {
                        name: "q2".into(),
                        value: "建议".into()
                    }
                ]
            )
            .is_err()
        );
        // Two answers for one radio question are ambiguous.
        assert!(
            build_form(
                &draft,
                &[
                    AnswerInput {
                        name: "q1".into(),
                        value: "1".into()
                    },
                    AnswerInput {
                        name: "q1".into(),
                        value: "2".into()
                    },
                    AnswerInput {
                        name: "q2".into(),
                        value: "建议".into()
                    }
                ]
            )
            .is_err()
        );
    }

    #[test]
    fn save_form_response_is_read_without_trusting_http_success_alone() {
        assert!(accepted(&serde_json::json!({"ok": true})));
        assert!(accepted(&serde_json::json!({"ok": "true"})));
        assert!(accepted(&serde_json::json!({"code": 0})));
        assert!(accepted(&serde_json::json!({"code": "200"})));
        assert!(!accepted(
            &serde_json::json!({"ok": false, "msg": "已评教"})
        ));
        assert!(!accepted(&serde_json::json!({"code": 1})));
        assert!(!accepted(&serde_json::json!({})));
        assert_eq!(
            response_message(&serde_json::json!({"ok": false, "msg": "已评教"})).as_deref(),
            Some("已评教")
        );
    }

    #[test]
    fn previews_are_bound_to_the_account_session_and_time() {
        let mut draft = draft();
        assert!(validate_draft(&draft, "account", 7).is_ok());
        assert!(validate_draft(&draft, "other", 7).is_err());
        assert!(validate_draft(&draft, "account", 8).is_err());
        draft.created = Instant::now() - TTL;
        assert!(validate_draft(&draft, "account", 7).is_err());
    }

    #[test]
    fn the_sixteen_parameters_round_trip_in_order() {
        let pairs = params().pairs();
        assert_eq!(pairs.len(), 16);
        assert_eq!(pairs[0].0, "assessment");
        assert_eq!(pairs[3].0, "data_jxb_id");
        assert_eq!(pairs[15].0, "termname");
        assert_eq!(pairs[3].1, "J1");
    }

    #[test]
    fn login_pages_are_not_mistaken_for_a_questionnaire() {
        assert!(looks_like_login(
            "<html><input name=\"execution\" value=\"e1s1\"></html>"
        ));
        assert!(looks_like_login("<title>统一身份认证</title>"));
        assert!(!looks_like_login(
            "<html><input type=\"radio\" name=\"q1\" value=\"1\"></html>"
        ));
    }
}
