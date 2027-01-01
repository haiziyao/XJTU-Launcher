//! 思源学堂 adapter. School queries use Login Core when available. Homework
//! submission is the only write path: it uploads user-chosen local files and
//! posts one submission, never retrying when the outcome is unknown.

mod parse;
#[cfg(test)]
mod tests;

use crate::{
    accounts::Account,
    network::{self, AccessMode, Transport},
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    time::Duration,
};
use url::Url;

pub(super) const BASE: &str = "https://lms.xjtu.edu.cn";
pub(super) const MEDIA_HOST: &str = "media.xjtu.edu.cn";
pub(super) const PLAYER_HOST: &str = "rms-v5.xjtu.edu.cn";
/// Replay videos are served from presigned S3 URLs on this host.
pub(super) const REVIEW_HOST: &str = "review-class.xjtu.edu.cn";
/// Attachment and replay downloads are user-initiated; keep a hard ceiling so a
/// wrong link cannot fill the disk.
const MAX_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;
/// Homework attachments are user-chosen; bound each upload and the whole call.
pub(super) const MAX_UPLOAD: u64 = 100 * 1024 * 1024;
pub(super) const MAX_UPLOAD_TOTAL: u64 = 200 * 1024 * 1024;
pub(crate) const MAX_UPLOAD_FILES: usize = 10;
const MAX_COMMENT: usize = 10_000;
pub(crate) const LOGIN_URL: &str = BASE;

/// Only document, media and code files. This keeps a prompt-injected tool call
/// from turning homework upload into a way to exfiltrate credentials such as
/// `auth.json` or extension-less private keys.
pub(super) const UPLOAD_EXTENSIONS: &[&str] = &[
    "pdf", "doc", "docx", "ppt", "pptx", "xls", "xlsx", "txt", "md", "csv", "rtf", "odt", "ods",
    "odp", "zip", "rar", "7z", "tar", "gz", "bz2", "xz", "png", "jpg", "jpeg", "gif", "bmp",
    "webp", "svg", "mp4", "mov", "avi", "mkv", "mp3", "wav", "m4a", "flac", "c", "cc", "cpp", "h",
    "hpp", "py", "java", "js", "ts", "m", "mm", "rs", "go", "sql", "tex", "bib", "ipynb", "html",
    "css", "xml", "yaml", "yml",
];

/// Returned when the LMS rejects the saved session. Callers may renew the
/// saved login once and retry a read; a submit that already reached the school
/// must never be retried.
pub(crate) const LOGIN_EXPIRED: &str = "思源学堂登录已失效，请重新登录校园账号";

/// Returned when the account has no saved LMS site session yet.
pub(crate) const LOGIN_REQUIRED: &str = "请先完成思源学堂登录";

/// A homework submission as the Agent asked for it. Files stay as paths until
/// the preview or submit step resolves and checks them.
#[derive(Clone, Debug)]
pub struct Homework {
    pub activity: u64,
    pub comment: String,
    pub files: Vec<String>,
    pub draft: bool,
}

pub(super) struct UploadFile {
    pub(super) path: PathBuf,
    pub(super) name: String,
    pub(super) size: u64,
}

/// One replay video as the capture page needs it. `download_url` is a
/// short-lived presigned address: it must stay out of logs, caches, error
/// messages and screenshots.
#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayVideo {
    pub label: String,
    pub size: u64,
    pub mute: bool,
    pub best_audio: bool,
    pub download_url: String,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReplayVideos {
    pub activity: u64,
    pub title: String,
    pub videos: Vec<ReplayVideo>,
}

impl Homework {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=9_999_999_999).contains(&self.activity) {
            return Err("作业编号无效".into());
        }
        if self.files.len() > MAX_UPLOAD_FILES {
            return Err(format!("一次最多上传 {MAX_UPLOAD_FILES} 个文件"));
        }
        if self.comment.chars().count() > MAX_COMMENT {
            return Err("作业文字内容过长".into());
        }
        if self.comment.contains('\0') {
            return Err("作业文字内容无效".into());
        }
        if self.comment.trim().is_empty() && self.files.is_empty() {
            return Err("请至少提供一个文件或一段文字".into());
        }
        Ok(())
    }
}

#[derive(Clone)]
pub(crate) enum Client {
    Saved {
        transport: Transport,
        mode: AccessMode,
    },
    Core(crate::context::CoreSession),
}

use parse::*;
pub(crate) use parse::{login_expired, media_url, upload_url};

// /my-courses is a read-only POST. Core automatically retries only GET/HEAD.
// Retry this one endpoint once after a confirmed expiry, never on MFA or network failure.
async fn course_list_with_renewal<F, Fut>(mut fetch: F) -> xjtu_login_core::Result<Value>
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = xjtu_login_core::Result<Value>>,
{
    use xjtu_login_core::Error;
    match fetch().await {
        Err(Error::SessionExpired) => fetch().await,
        Err(Error::Http(_, status)) if status.as_u16() == 401 || status.is_redirection() => {
            fetch().await
        }
        other => other,
    }
}

impl Client {
    pub fn connect(account: &Account) -> Result<Self, String> {
        let site = account.sites.get("lms").ok_or(LOGIN_REQUIRED)?;
        let cookies = site
            .cookies
            .as_deref()
            .filter(|cookies| !cookies.is_empty())
            .ok_or(LOGIN_REQUIRED)?;
        Self::with_cookies(cookies, account.mode)
    }

    /// Fast probe: is the saved `sites["lms"]` cookie jar still accepted by
    /// 思源学堂? Used before opening the campus window so an expired session
    /// can be renewed before the user lands on the login page.
    pub async fn session_alive(account: &Account) -> bool {
        let Some(cookies) = account
            .sites
            .get("lms")
            .and_then(|site| site.cookies.as_deref())
            .map(str::trim)
            .filter(|cookies| !cookies.is_empty())
        else {
            return false;
        };
        let Ok(transport) = Transport::with_timeout(Some(cookies), Duration::from_secs(4)) else {
            return false;
        };
        let client = Self::Saved {
            transport,
            mode: account.mode,
        };
        client
            .get("/api/profile")
            .await
            .is_ok_and(|v| v.get("id").and_then(Value::as_u64).is_some_and(|id| id > 0))
    }

    fn with_cookies(cookies: &str, mode: AccessMode) -> Result<Self, String> {
        Ok(Self::Saved {
            transport: Transport::new(Some(cookies))?,
            mode,
        })
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<Value, String> {
        let response = request
            .header("Referer", format!("{BASE}/"))
            .header("Accept", "application/json")
            .header("X-Requested-With", "XMLHttpRequest")
            .send()
            .await
            .map_err(|_| "无法连接思源学堂，请检查网络后重试")?;
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err(LOGIN_EXPIRED.into());
        }
        if !status.is_success() {
            return Err(format!("思源学堂服务暂不可用（HTTP {}）", status.as_u16()));
        }
        let value: Value = response
            .json()
            .await
            .map_err(|_| "思源学堂返回了非预期数据".to_string())?;
        // The LMS now answers an expired session with HTTP 200 and a JSON body
        // pointing at /login, which used to surface as a misleading "格式已变化".
        if login_expired(&value) {
            return Err(LOGIN_EXPIRED.into());
        }
        Ok(value)
    }

    // Only the existing cookie client may stream files or submit homework.
    fn saved(&self) -> Result<(&Transport, AccessMode), String> {
        match self {
            Self::Saved { transport, mode } => Ok((transport, *mode)),
            Self::Core(_) => Err("只读校园查询不能用于文件传输或作业提交".into()),
        }
    }

    async fn get(&self, path: &str) -> Result<Value, String> {
        let logical = url(path)?;
        match self {
            Self::Core(session) => session
                .requester()
                .get(logical.as_str())
                .header("X-Requested-With", "XMLHttpRequest")
                .header("Referer", format!("{BASE}/"))
                .send_json()
                .await
                .map_err(|err| err.to_string()),
            Self::Saved { transport, mode } => {
                let address = Transport::address(&logical, *mode)?;
                self.send(transport.client.get(address)).await
            }
        }
    }

    async fn activity_data(&self, id: u64) -> Result<Value, String> {
        match self {
            Self::Core(session) => session
                .services()
                .learning()
                .activity(id)
                .await
                .map_err(|err| err.to_string()),
            Self::Saved { .. } => self.get(&format!("/api/activities/{id}")).await,
        }
    }

    async fn post_json(&self, path: &str, body: &Value) -> Result<Value, String> {
        let (transport, mode) = self.saved()?;
        let address = Transport::address(&url(path)?, mode)?;
        self.send(transport.client.post(address).json(body)).await
    }

    pub async fn courses(&self) -> Result<Value, String> {
        // Keep course dates, semester labels and teacher fields absent from the typed Course.
        let path = url("/api/my-courses")?;
        let value = match self {
            Self::Core(session) => course_list_with_renewal(|| {
                session
                    .requester()
                    .post(path.as_str())
                    .header("X-Requested-With", "XMLHttpRequest")
                    .header("Referer", format!("{BASE}/"))
                    .send_json()
            })
            .await
            .map_err(|err| err.to_string())?,
            Self::Saved { transport, mode } => {
                self.send(transport.client.post(Transport::address(&path, *mode)?))
                    .await?
            }
        };
        let courses = value
            .get("courses")
            .and_then(Value::as_array)
            .ok_or("思源学堂课程列表格式已变化")?;
        Ok(json!({
            "courses": courses.iter().filter_map(course).collect::<Vec<_>>()
        }))
    }

    pub async fn activities(&self, course: u64) -> Result<Value, String> {
        let activities = match self {
            Self::Core(session) => session
                .services()
                .learning()
                .activities(course)
                .await
                .map_err(|err| err.to_string())?,
            Self::Saved { .. } => {
                let mut value = self
                    .get(&format!("/api/courses/{course}/activities"))
                    .await?;
                value
                    .get_mut("activities")
                    .and_then(Value::as_array_mut)
                    .map(std::mem::take)
                    .ok_or("思源学堂活动列表格式已变化")?
            }
        };
        let mut rows = activities.iter().filter_map(activity).collect::<Vec<_>>();
        // The list does not carry the student's submission state, so a
        // submitted homework would otherwise read as merely 已截止. Read the
        // homework details for the submission count; failures keep the
        // unknown state instead of inventing one.
        let homework = rows
            .iter()
            .filter(|row| row["type"] == "homework")
            .filter_map(|row| row["id"].as_u64())
            .collect::<Vec<_>>();
        let (details, _) = self.details_of(&homework).await;
        for detail in details {
            let id = detail["id"].as_u64().unwrap_or(0);
            if let Some(row) = rows.iter_mut().find(|row| row["id"].as_u64() == Some(id)) {
                row["submitCount"] = detail["submitCount"].clone();
                row["closed"] = detail["closed"].clone();
                row["resubmitOpen"] = detail["resubmitOpen"].clone();
            }
        }
        Ok(json!({
            "course": course,
            "activities": rows
        }))
    }

    pub async fn activity(&self, id: u64) -> Result<Value, String> {
        let value = self.activity_data(id).await?;
        let mut detail = activity_detail(&value);
        if detail["type"] == "lesson" && !detail["replayCode"].as_str().unwrap_or("").is_empty() {
            if let Ok(url) = self.player(id).await {
                detail["player"] = json!(url);
            }
        }
        Ok(detail)
    }

    /// Resolve the direct replay videos for one lesson. The LMS player URL
    /// carries a short-lived token; RMS exchanges it for a bearer token and
    /// returns presigned S3 `download_url`s that need no cookies. The bearer
    /// token stays here, and only the video addresses cross the IPC boundary.
    pub async fn replay_videos(&self, activity: u64) -> Result<ReplayVideos, String> {
        if !(1..=9_999_999_999).contains(&activity) {
            return Err("回放编号无效".into());
        }
        let (transport, _) = self.saved()?;
        let detail = self.activity(activity).await?;
        if detail["type"] != "lesson" {
            return Err("该活动不是课程回放".into());
        }
        let replay = detail["replayCode"].as_str().unwrap_or("");
        let player = detail["player"].as_str().unwrap_or("");
        if replay.is_empty() || player.is_empty() {
            return Err("这节课暂时没有可用的回放".into());
        }
        let token = Url::parse(player)
            .ok()
            .and_then(|url| {
                url.query_pairs()
                    .find(|(key, _)| key == "token")
                    .map(|(_, value)| value.into_owned())
            })
            .filter(|value| !value.is_empty())
            .ok_or("回放地址缺少令牌")?;
        let response = transport
            .client
            .get("https://rms-v5.xjtu.edu.cn/api/v1/auth/embed-token")
            .query(&[("token", token)])
            .send()
            .await
            .map_err(|_| "RMS 令牌服务连接失败")?;
        let value: Value = response.json().await.map_err(|_| "RMS 令牌响应格式异常")?;
        let rms = value
            .pointer("/data")
            .and_then(Value::as_str)
            .filter(|token| !token.is_empty())
            .ok_or("RMS 未返回令牌")?;
        let response = transport
            .client
            .get(format!(
                "https://rms-v5.xjtu.edu.cn/api/embed/lesson-activities/captures/{replay}"
            ))
            .query(&[("lesson_activity_id", activity.to_string())])
            .header("Authorization", format!("Bearer {rms}"))
            .send()
            .await
            .map_err(|_| "回放视频服务连接失败")?;
        let status = response.status();
        let value: Value = response.json().await.map_err(|_| "回放视频响应格式异常")?;
        if !status.is_success() {
            return Err(format!("回放视频服务返回 HTTP {status}"));
        }
        let videos = value
            .pointer("/data/lesson_videos")
            .or_else(|| value.get("lesson_videos"))
            .and_then(Value::as_array)
            .ok_or("回放视频响应格式异常")?
            .iter()
            .filter_map(replay_video)
            .collect::<Vec<_>>();
        if videos.is_empty() {
            return Err("这节课没有可播放的回放视频".into());
        }
        Ok(ReplayVideos {
            activity,
            title: detail["title"].as_str().unwrap_or("").to_string(),
            videos,
        })
    }

    /// Read the current user's submissions for one homework, including the
    /// teacher's score and comments. This is read-only.
    pub async fn submissions(&self, activity: u64) -> Result<Value, String> {
        let detail = self.activity_data(activity).await?;
        if text(detail.get("type")) != "homework" {
            return Err("该活动不是作业，没有提交记录".into());
        }
        let group = detail
            .get("submit_by_group")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let list = match self {
            Self::Core(session) => session
                .services()
                .learning()
                .submissions(activity)
                .await
                .map_err(|err| err.to_string())?,
            Self::Saved { .. } => {
                let path = if group {
                    let group_id = detail
                        .get("group_id")
                        .and_then(Value::as_u64)
                        .or_else(|| detail.pointer("/data/group_id").and_then(Value::as_u64))
                        .filter(|id| *id > 0)
                        .ok_or("这是一次小组作业，但思源学堂没有返回小组编号")?;
                    format!("/api/activities/{activity}/groups/{group_id}/submission_list")
                } else {
                    let user = self
                        .get("/api/profile")
                        .await?
                        .get("id")
                        .and_then(Value::as_u64)
                        .filter(|id| *id > 0)
                        .ok_or("无法获取思源学堂用户编号")?;
                    format!("/api/activities/{activity}/students/{user}/submission_list")
                };
                let mut value = self.get(&path).await?;
                value
                    .get_mut("list")
                    .and_then(Value::as_array_mut)
                    .map(std::mem::take)
                    .ok_or("思源学堂提交记录格式已变化")?
            }
        };
        Ok(json!({
            "activity": activity,
            "title": text(detail.get("title")),
            "courseId": detail.get("course_id").and_then(Value::as_u64),
            "end": campus_time(detail.get("end_time")),
            "closed": detail.get("is_closed").and_then(Value::as_bool).unwrap_or(false),
            "submitByGroup": group,
            "submissions": list.iter().filter_map(submission).collect::<Vec<_>>(),
        }))
    }

    /// One scan of the current semester's activity lists and details, feeding
    /// both 待办 and 资料库. Doing it in one request means opening the two pages
    /// shares one cache entry instead of asking the LMS twice.
    pub async fn overview(&self) -> Result<Value, String> {
        let courses = self.current_courses().await?;
        // Courses in one cohort can carry different academic-year labels; show
        // the label most of them agree on. `termLabel` is the derived semester
        // (`2026-2027 秋季学期`), because 思源学堂 usually leaves `term` empty.
        let mut labels: HashMap<String, usize> = HashMap::new();
        for course in &courses {
            let label = course_semester_label(course);
            if !label.is_empty() {
                *labels.entry(label).or_insert(0) += 1;
            }
        }
        let semester = labels
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(label, _)| label)
            .unwrap_or_default();
        let (lists, mut failed) = self.activity_lists(&courses).await;
        let mut owners = HashMap::new();
        let mut ids = Vec::new();
        for (course, items) in lists {
            let course_id = course["id"].as_u64().unwrap_or(0);
            let course_name = text(course.get("name"));
            let course_semester = course_semester_label(&course);
            for item in items {
                let kind = text(item.get("type"));
                if !matches!(kind.as_str(), "homework" | "material")
                    || item.get("published").and_then(Value::as_bool) == Some(false)
                {
                    continue;
                }
                let Some(id) = item.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                ids.push(id);
                owners.insert(
                    id,
                    (course_id, course_name.clone(), course_semester.clone()),
                );
            }
        }
        let (details, detail_failures) = self.details_of(&ids).await;
        failed += detail_failures;
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        let mut files = Vec::new();
        for detail in details {
            let activity = detail["id"].as_u64().unwrap_or(0);
            let (course_id, course_name, course_semester) = owners
                .get(&activity)
                .cloned()
                .unwrap_or((0, String::new(), String::new()));
            match text(detail.get("type")).as_str() {
                "homework" => {
                    let submitted = detail["submitCount"].as_u64().unwrap_or(0) > 0;
                    if submitted || detail["closed"].as_bool().unwrap_or(false) {
                        continue;
                    }
                    rows.push(json!({
                        "id": activity,
                        "courseId": course_id,
                        "course": course_name,
                        "semester": course_semester,
                        "title": detail["title"],
                        "start": detail["start"],
                        "end": detail["end"],
                        "submitByGroup": detail["submitByGroup"],
                        "submitTimes": detail["submitTimes"],
                        "submitCount": detail["submitCount"],
                    }));
                }
                "material" => {
                    for upload in detail["uploads"].as_array().into_iter().flatten() {
                        let Some(id) = upload.get("id").and_then(Value::as_u64) else {
                            continue;
                        };
                        if !seen.insert(id) {
                            continue;
                        }
                        files.push(json!({
                            "courseId": course_id,
                            "course": course_name,
                            "semester": course_semester,
                            "activity": activity,
                            "title": detail["title"],
                            "end": detail["end"],
                            "file": upload,
                        }));
                    }
                }
                _ => {}
            }
        }
        rows.sort_by(|left, right| {
            let left_end = left["end"].as_str().unwrap_or("");
            let right_end = right["end"].as_str().unwrap_or("");
            match (left_end.is_empty(), right_end.is_empty()) {
                (true, true) => std::cmp::Ordering::Equal,
                (true, false) => std::cmp::Ordering::Greater,
                (false, true) => std::cmp::Ordering::Less,
                _ => left_end.cmp(right_end),
            }
        });
        files.sort_by(|left, right| {
            let course = text(left.get("course")).cmp(&text(right.get("course")));
            course
                .then_with(|| text(left.get("title")).cmp(&text(right.get("title"))))
                .then_with(|| {
                    text(left.pointer("/file/name")).cmp(&text(right.pointer("/file/name")))
                })
        });
        Ok(json!({
            "semester": semester,
            "rows": rows,
            "files": files,
            "failed": failed,
        }))
    }

    /// The school's official todo list, the only source for 待办. The
    /// per-course `submitCount` in activity details stays 0 after a real
    /// submission, so filtering on it left submitted homework on the page;
    /// `/api/todos` already excludes submitted and closed work.
    pub async fn todos(&self) -> Result<Value, String> {
        let value = self.get("/api/todos").await?;
        let rows = todo_rows(&value, &campus_now())?;
        Ok(json!({
            "semester": todo_semester(&rows),
            "items": rows,
            "partial": false,
            "failures": [],
        }))
    }

    /// The current term's courses with every homework activity, used by the
    /// 工作台 sync to create course folders and keep an assignment list.
    pub async fn workbench(&self) -> Result<Value, String> {
        let all = self.courses().await?;
        let all = all["courses"].as_array().cloned().unwrap_or_default();
        let group = current_course_group(&all, &campus_today());
        let mut labels: HashMap<String, usize> = HashMap::new();
        for course in &group {
            let label = text(course.get("termLabel"));
            if !label.is_empty() {
                *labels.entry(label).or_insert(0) += 1;
            }
        }
        let term = labels
            .into_iter()
            .max_by_key(|(_, count)| *count)
            .map(|(label, _)| label)
            .unwrap_or_default();
        let courses: Vec<Value> = group
            .into_iter()
            .filter(|course| term.is_empty() || text(course.get("termLabel")) == term)
            .collect();
        let (lists, mut failed) = self.activity_lists(&courses).await;
        let mut owners = HashMap::new();
        let mut ids = Vec::new();
        for (course, items) in &lists {
            let Some(course_id) = course.get("id").and_then(Value::as_u64) else {
                continue;
            };
            for item in items {
                if text(item.get("type")) != "homework"
                    || item.get("published").and_then(Value::as_bool) == Some(false)
                {
                    continue;
                }
                if let Some(id) = item.get("id").and_then(Value::as_u64) {
                    ids.push(id);
                    owners.insert(id, course_id);
                }
            }
        }
        let (details, detail_failures) = self.details_of(&ids).await;
        failed += detail_failures;
        let mut assignments: HashMap<u64, Vec<Value>> = HashMap::new();
        for detail in details {
            let Some(id) = detail.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let Some(course_id) = owners.get(&id).copied() else {
                continue;
            };
            assignments.entry(course_id).or_default().push(json!({
                "id": id,
                "title": detail["title"],
                "start": detail["start"],
                "end": detail["end"],
                "closed": detail["closed"],
                "submitCount": detail["submitCount"],
                "submitByGroup": detail["submitByGroup"],
            }));
        }
        let mut out = Vec::new();
        for course in courses {
            let Some(id) = course.get("id").and_then(Value::as_u64) else {
                continue;
            };
            let mut list = assignments.remove(&id).unwrap_or_default();
            list.sort_by(|left, right| {
                let left_end = left["end"].as_str().unwrap_or("");
                let right_end = right["end"].as_str().unwrap_or("");
                match (left_end.is_empty(), right_end.is_empty()) {
                    (true, true) => std::cmp::Ordering::Equal,
                    (true, false) => std::cmp::Ordering::Greater,
                    (false, true) => std::cmp::Ordering::Less,
                    _ => left_end.cmp(right_end),
                }
            });
            out.push(json!({
                "id": id,
                "name": course["name"],
                "code": course["code"],
                "subjectCode": course["subjectCode"],
                "term": term,
                "start": course["start"],
                "end": course["end"],
                "assignments": list,
            }));
        }
        Ok(json!({
            "term": term,
            "courses": out,
            "failed": failed,
        }))
    }

    async fn current_courses(&self) -> Result<Vec<Value>, String> {
        let value = self.courses().await?;
        let courses = value["courses"].as_array().cloned().unwrap_or_default();
        Ok(current_course_group(&courses, &campus_today()))
    }

    /// Fetch activity lists for a few courses at a time. The LMS is happiest
    /// with a small number of parallel requests, and one bad course must not
    /// sink the whole aggregation.
    async fn activity_lists(&self, courses: &[Value]) -> (Vec<(Value, Vec<Value>)>, usize) {
        let mut result = Vec::new();
        let mut failed = 0;
        for chunk in courses.chunks(6) {
            let mut tasks = Vec::new();
            for course in chunk {
                let Some(id) = course.get("id").and_then(Value::as_u64) else {
                    continue;
                };
                let client = self.clone();
                tasks.push((
                    course.clone(),
                    tokio::spawn(async move {
                        client.activities(id).await.map(|value| {
                            value["activities"].as_array().cloned().unwrap_or_default()
                        })
                    }),
                ));
            }
            for (course, task) in tasks {
                match task.await {
                    Ok(Ok(items)) => result.push((course, items)),
                    _ => failed += 1,
                }
            }
        }
        (result, failed)
    }

    /// Read activity details for homework/material rows, a few at a time.
    async fn details_of(&self, ids: &[u64]) -> (Vec<Value>, usize) {
        let mut result = Vec::new();
        let mut failed = 0;
        for chunk in ids.chunks(6) {
            let mut tasks = Vec::new();
            for id in chunk {
                let client = self.clone();
                let id = *id;
                tasks.push(tokio::spawn(async move { client.activity(id).await }));
            }
            for task in tasks {
                match task.await {
                    Ok(Ok(detail)) => result.push(detail),
                    _ => failed += 1,
                }
            }
        }
        (result, failed)
    }

    async fn player(&self, id: u64) -> Result<String, String> {
        let value = self
            .get(&format!("/api/lessons/{id}/player-url?from_page=course"))
            .await?;
        value
            .get("url")
            .and_then(Value::as_str)
            .and_then(player_url)
            .ok_or_else(|| "回放地址不受支持".into())
    }

    /// Resolve a fresh, uncached short-lived RMS replay player URL for one
    /// lesson.
    pub async fn open_replay(&self, id: u64) -> Result<Url, String> {
        if !(1..=9_999_999_999).contains(&id) {
            return Err("回放编号无效".into());
        }
        let raw = self.player(id).await?;
        Url::parse(&raw).map_err(|_| "回放地址不受支持".into())
    }

    /// Resolve a blob to the media URL that can be opened or downloaded without
    /// the LMS cookies.
    async fn file_url(&self, upload_id: u64) -> Result<Url, String> {
        if !(1..=9_999_999_999).contains(&upload_id) {
            return Err("附件编号无效".into());
        }
        let (transport, mode) = self.saved()?;
        let address = Transport::address(&url(&format!("/api/uploads/{upload_id}/blob"))?, mode)?;
        let response = transport
            .client
            .get(address)
            .send()
            .await
            .map_err(|_| "无法获取附件，请检查网络后重试")?;
        if response.status().as_u16() != 302 {
            return Err("附件暂时无法打开".into());
        }
        let location = response
            .headers()
            .get("location")
            .and_then(|value| value.to_str().ok())
            .ok_or("附件地址缺失")?;
        media_url(location, mode)
    }

    pub async fn open_file(&self, upload_id: u64) -> Result<Url, String> {
        self.file_url(upload_id).await
    }

    /// Stream an attachment to `path` and return the number of bytes written.
    /// Bytes go to a sibling `.part` file and are renamed only on success, so a
    /// broken download never leaves a truncated file where the user expects it.
    pub async fn save_file(&self, upload_id: u64, path: &Path) -> Result<u64, String> {
        let media = self.file_url(upload_id).await?;
        // Keep the session cookies: through WebVPN the mapped media URL is
        // only served to an authenticated portal session.
        let client = reqwest::Client::builder()
            .cookie_provider(self.saved()?.0.cookies.clone())
            .user_agent(crate::network::USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(300))
            .build()
            .map_err(|_| "无法创建附件连接")?;
        let mut response = client
            .get(media)
            .send()
            .await
            .map_err(|_| "无法连接附件服务器，请检查网络后重试")?;
        if !response.status().is_success() {
            return Err(format!(
                "附件服务器返回 HTTP {}",
                response.status().as_u16()
            ));
        }
        if response
            .content_length()
            .is_some_and(|len| len > MAX_DOWNLOAD)
        {
            return Err("附件超过 2 GB，未下载".into());
        }
        let temp = path.with_file_name(format!(
            ".{}.part",
            path.file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("附件")
        ));
        let written = async {
            let mut file = tokio::fs::File::create(&temp)
                .await
                .map_err(|_| "无法写入所选位置")?;
            use tokio::io::AsyncWriteExt;
            let mut written = 0u64;
            while let Some(chunk) = response.chunk().await.map_err(|_| "附件下载中断")? {
                written += chunk.len() as u64;
                if written > MAX_DOWNLOAD {
                    return Err("附件超过 2 GB，已停止下载".to_string());
                }
                file.write_all(&chunk).await.map_err(|_| "写入附件失败")?;
            }
            file.flush().await.map_err(|_| "写入附件失败")?;
            Ok::<u64, String>(written)
        }
        .await;
        match written {
            Ok(written) => {
                // Windows refuses to rename over an existing file; the user
                // already agreed to replace it in the save dialog.
                if tokio::fs::rename(&temp, path).await.is_err() {
                    if tokio::fs::remove_file(path).await.is_err() {
                        let _ = tokio::fs::remove_file(&temp).await;
                        return Err("无法保存附件".into());
                    }
                    tokio::fs::rename(&temp, path)
                        .await
                        .map_err(|_| "无法保存附件".to_string())?;
                }
                Ok(written)
            }
            Err(error) => {
                let _ = tokio::fs::remove_file(&temp).await;
                Err(error)
            }
        }
    }

    /// Validate a submission without touching files or the school: the Agent
    /// should show this to the user before asking for confirmation.
    pub async fn homework_preview(&self, request: &Homework) -> Result<Value, String> {
        request.validate()?;
        let value = self
            .get(&format!("/api/activities/{}", request.activity))
            .await?;
        if text(value.get("type")) != "homework" {
            return Err("该活动不是作业，不能提交".into());
        }
        let files = resolve_files(&request.files).await?;
        let total: u64 = files.iter().map(|file| file.size).sum();
        Ok(json!({
            "confirmRequired": true,
            "activity": request.activity,
            "title": text(value.get("title")),
            "courseId": value.get("course_id").and_then(Value::as_u64),
            "start": campus_time(value.get("start_time")),
            "end": campus_time(value.get("end_time")),
            "closed": value.get("is_closed").and_then(Value::as_bool).unwrap_or(false),
            "resubmitOpen": value.get("is_resubmit_open").and_then(Value::as_bool).unwrap_or(false),
            "canSubmit": true,
            "submitCount": value.get("user_submit_count").and_then(Value::as_u64),
            "draft": request.draft,
            "comment": request.comment.trim(),
            "files": files.iter().map(|file| json!({
                "name": file.name,
                "size": file.size,
            })).collect::<Vec<_>>(),
            "totalSize": total,
            "note": "预览阶段没有上传或提交。请向用户复述课程、作业、文件和文字；用户明确确认后再带 confirm=true 调用。",
        }))
    }

    /// Upload the attachments and submit once. Any error that leaves the
    /// server's answer unknown is reported as such and never retried.
    pub async fn homework_submit(&self, request: &Homework) -> Result<Value, String> {
        let (transport, access_mode) = self.saved()?;
        request.validate()?;
        let value = self
            .get(&format!("/api/activities/{}", request.activity))
            .await?;
        let title = text(value.get("title"));
        if text(value.get("type")) != "homework" {
            return Err("该活动不是作业，不能提交".into());
        }
        let files = resolve_files(&request.files).await?;
        let mode = text(value.pointer("/data/mode"));
        let mut uploads = Vec::new();
        for file in &files {
            match self.upload(file).await {
                Ok(id) => uploads.push(id),
                Err(error) => {
                    for id in &uploads {
                        self.delete_upload(*id).await;
                    }
                    return Err(error);
                }
            }
        }
        let body = json!({
            "comment": request.comment.trim(),
            "uploads": uploads,
            "slides": [],
            "is_draft": request.draft,
            "mode": if mode.is_empty() { "normal" } else { &mode },
            "other_resources": [],
            "uploads_in_rich_text": [],
        });
        let address = Transport::address(
            &url(&format!(
                "/api/course/activities/{}/submissions",
                request.activity
            ))?,
            access_mode,
        )?;
        let response = transport
            .client
            .post(address)
            .header("Referer", format!("{BASE}/"))
            .header("Accept", "application/json")
            .header("X-Requested-With", "XMLHttpRequest")
            .json(&body)
            .send()
            .await;
        let response = match response {
            Ok(response) => response,
            Err(_) => {
                return Err("提交结果未知：网络中断。请先到思源学堂查看该作业是否已经提交，确认前不要重复提交。".into())
            }
        };
        let status = response.status();
        if status.is_redirection() || matches!(status.as_u16(), 401 | 403) {
            return Err("思源学堂登录已失效，请刷新后重试；本次作业尚未确认提交".into());
        }
        let bytes =
            match response.bytes().await {
                Ok(bytes) => bytes,
                Err(_) => return Err(
                    "提交结果未知：读取响应时网络中断。请先到思源学堂确认，确认前不要重复提交。"
                        .into(),
                ),
            };
        let answer: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        // A success status with an unexpected body (for example an HTML login
        // page) cannot prove the submission exists, so report it as unknown.
        if status.is_success() && !answer.is_object() {
            return Err(
                "提交结果未知：思源学堂返回了无法识别的内容。请先到思源学堂查看，确认前不要重复提交。"
                    .into(),
            );
        }
        if !status.is_success() {
            if status.is_client_error() {
                // The school refused the request, so the uploaded files are
                // orphaned; remove them without retrying the submission.
                for id in &uploads {
                    self.delete_upload(*id).await;
                }
                let reason = server_reason(&answer);
                return Err(if reason.is_empty() {
                    format!("思源学堂拒绝提交（HTTP {}）", status.as_u16())
                } else {
                    format!("思源学堂拒绝提交：{reason}")
                });
            }
            return Err(format!(
                "提交结果未知：思源学堂返回 HTTP {}。请先到思源学堂查看，确认前不要重复提交。",
                status.as_u16()
            ));
        }
        let submission = answer.get("submission");
        let message = text(answer.get("message"));
        Ok(json!({
            "activity": request.activity,
            "title": title,
            "courseId": value.get("course_id").and_then(Value::as_u64),
            "draft": request.draft,
            "submissionId": submission.and_then(|item| item.get("id")).and_then(Value::as_u64),
            "submittedAt": submission.map(|item| campus_time(item.get("submit_time"))).unwrap_or_default(),
            "files": files.iter().map(|file| json!({
                "name": file.name,
                "size": file.size,
            })).collect::<Vec<_>>(),
            "message": if message.is_empty() {
                if request.draft { "草稿已保存" } else { "作业已提交" }.to_string()
            } else {
                message
            },
        }))
    }

    async fn upload(&self, file: &UploadFile) -> Result<u64, String> {
        let metadata = self
            .post_json(
                "/api/uploads",
                &json!({
                    "name": file.name,
                    "size": file.size,
                    "parent_type": null,
                    "parent_id": 0,
                    "is_scorm": false,
                    "is_wmpkg": false,
                    "source": "",
                    "is_marked_attachment": false,
                    "embed_material_type": "",
                }),
            )
            .await?;
        let id = metadata
            .get("id")
            .and_then(Value::as_u64)
            .filter(|id| *id > 0)
            .ok_or("思源学堂没有返回上传编号")?;
        let storage = text(metadata.get("storage_type"));
        if !matches!(storage.as_str(), "MEDIA" | "LOCAL" | "") {
            self.delete_upload(id).await;
            return Err(format!("思源学堂使用暂不支持的存储方式（{storage}）"));
        }
        let raw = metadata
            .get("upload_url")
            .and_then(Value::as_str)
            .ok_or("思源学堂没有返回上传地址")?;
        let address = match upload_url(raw, id) {
            Ok(address) => address,
            Err(error) => {
                self.delete_upload(id).await;
                return Err(error);
            }
        };
        let part = match reqwest::multipart::Part::file(&file.path).await {
            Ok(part) => part.file_name(file.name.clone()),
            Err(_) => {
                self.delete_upload(id).await;
                return Err("无法读取要上传的文件".into());
            }
        };
        let form = reqwest::multipart::Form::new().part("file", part);
        // The transport's 25-second budget is for small API calls; a large
        // attachment needs more time.
        let client = match reqwest::Client::builder()
            .timeout(Duration::from_secs(600))
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(crate::network::USER_AGENT)
            .build()
        {
            Ok(client) => client,
            Err(_) => {
                self.delete_upload(id).await;
                return Err("无法创建上传连接".into());
            }
        };
        let response = client
            .put(address)
            .header("Referer", format!("{BASE}/"))
            .multipart(form)
            .send()
            .await;
        match response {
            Ok(response) if response.status().is_success() => Ok(id),
            Ok(response) => {
                let status = response.status();
                self.delete_upload(id).await;
                Err(format!("文件上传失败（HTTP {}）", status.as_u16()))
            }
            Err(_) => {
                self.delete_upload(id).await;
                Err("文件上传中断，已取消本次上传".into())
            }
        }
    }

    /// Best-effort cleanup; a failed delete must not hide the original error.
    async fn delete_upload(&self, id: u64) {
        let Ok(path) = url(&format!("/api/uploads/{id}")) else {
            return;
        };
        let Ok((transport, mode)) = self.saved() else {
            return;
        };
        let Ok(address) = Transport::address(&path, mode) else {
            return;
        };
        let _ = transport
            .client
            .delete(address)
            .header("Referer", format!("{BASE}/"))
            .header("Accept", "application/json")
            .header("X-Requested-With", "XMLHttpRequest")
            .send()
            .await;
    }
}
