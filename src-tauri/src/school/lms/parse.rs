use super::*;
use std::path::{Component, Path};

/// The activity detail lags behind the school's real state (a late-submission
/// window opened by the teacher can be invisible here, and `user_submit_count`
/// stays 0 after a successful submission), so the app never pre-judges whether
/// a submission will be accepted. The school decides; a refusal comes back as
/// its own 4xx message.
pub(super) fn text(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.trim().to_string(),
        Some(Value::Number(number)) => number.to_string(),
        _ => String::new(),
    }
}

/// 思源学堂 returns UTC ISO times ("…Z"). Convert zoned values to campus time
/// (UTC+8, no daylight saving) so pages, the Agent and MCP read the same
/// clock; values without a zone are already local and pass through.
pub(super) fn campus_time(value: Option<&Value>) -> String {
    let raw = text(value);
    local_time(&raw).unwrap_or(raw)
}

pub(super) fn local_time(raw: &str) -> Option<String> {
    let (date, clock) = raw.split_once('T')?;
    let mut ymd = date.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (ymd.next()??, ymd.next()??, ymd.next()??);
    let (clock, offset) = if let Some(clock) = clock.strip_suffix(['Z', 'z']) {
        (clock, 0)
    } else {
        let at = clock.rfind(['+', '-'])?;
        let (clock, zone) = clock.split_at(at);
        let digits: String = zone[1..].chars().filter(|c| *c != ':').collect();
        if digits.len() != 4 {
            return None;
        }
        let minutes = digits[..2].parse::<i64>().ok()? * 60 + digits[2..].parse::<i64>().ok()?;
        (
            clock,
            if zone.starts_with('-') {
                -minutes
            } else {
                minutes
            },
        )
    };
    let mut hms = clock.split(':');
    let hour = hms.next()?.parse::<i64>().ok()?;
    let minute = hms.next()?.parse::<i64>().ok()?;
    let second = hms
        .next()
        .map(|part| part.get(..2).unwrap_or(part).parse::<i64>().ok())
        .unwrap_or(Some(0))?;
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    // Howard Hinnant's days-from-civil and civil-from-days.
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + day - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    let total = days * 1440 + hour * 60 + minute - offset + 8 * 60;
    let (z, minutes) = (total.div_euclid(1440) + 719_468, total.rem_euclid(1440));
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Some(format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{second:02}",
        minutes / 60,
        minutes % 60
    ))
}

/// Now in campus time (UTC+8), `YYYY-MM-DD HH:MM:SS` like every other LMS time.
pub(super) fn campus_now() -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs() as i64)
        .unwrap_or(0)
        + 8 * 3600;
    let days = seconds.div_euclid(86_400);
    let clock = seconds.rem_euclid(86_400);
    let (year, month, day) = civil_date(days);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02}",
        clock / 3600,
        clock % 3600 / 60,
        clock % 60
    )
}

/// Today in campus time (UTC+8), used to pick the courses that are running now.
pub(super) fn campus_today() -> String {
    campus_now()[..10].to_string()
}

/// Howard Hinnant's civil-from-days: the calendar date of a Unix day number.
pub(super) fn civil_date(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub(super) fn course_day(value: Option<&Value>) -> String {
    let raw = text(value);
    let day = raw.get(..10).unwrap_or(&raw);
    let bytes = day.as_bytes();
    if bytes.len() == 10 && bytes[4] == b'-' && bytes[7] == b'-' {
        day.to_string()
    } else {
        String::new()
    }
}

/// Days since 1970-01-01 for a `YYYY-MM-DD` string; lets the current-term rule
/// group courses whose start dates are a few days apart.
pub(super) fn day_number(day: &str) -> Option<i64> {
    let mut parts = day.split('-').map(|part| part.parse::<i64>().ok());
    let (year, month, date) = (parts.next()??, parts.next()??, parts.next()??);
    if !(1..=12).contains(&month) || !(1..=31).contains(&date) {
        return None;
    }
    let (y, m) = if month <= 2 {
        (year - 1, month + 9)
    } else {
        (year, month - 3)
    };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * m + 2) / 5 + date - 1;
    Some(era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468)
}

/// Courses scheduled for today. Most LMS courses have an empty end date, so
/// when no course is explicitly running the newest start-date cohort (within a
/// month) is used. That keeps the aggregate on one term instead of scanning
/// every semester ever taken.
pub(super) fn current_course_group(courses: &[Value], today: &str) -> Vec<Value> {
    let today = day_number(today).unwrap_or(i64::MAX);
    // Courses that explicitly cover today define the term. Other courses in
    // the same term often have an empty end date, so include the whole start
    // window around the running ones instead of only the dated courses.
    let active_starts: Vec<i64> = courses
        .iter()
        .filter_map(|course| {
            let start = day_number(&course_day(course.get("start")))?;
            let end = day_number(&course_day(course.get("end")))?;
            (start <= today && today <= end).then_some(start)
        })
        .collect();
    if let (Some(low), Some(high)) = (active_starts.iter().min(), active_starts.iter().max()) {
        return courses
            .iter()
            .filter(|course| {
                day_number(&course_day(course.get("start")))
                    .is_some_and(|start| ((*low - 30)..=(*high + 30)).contains(&start))
            })
            .cloned()
            .collect();
    }
    let anchor = courses
        .iter()
        .filter_map(|course| {
            let start = day_number(&course_day(course.get("start")))?;
            (start <= today).then_some(start)
        })
        .max()
        .or_else(|| {
            courses
                .iter()
                .filter_map(|course| day_number(&course_day(course.get("start"))))
                .filter(|start| *start > today)
                .min()
        });
    let Some(anchor) = anchor else {
        return courses.to_vec();
    };
    let group: Vec<Value> = courses
        .iter()
        .filter(|course| {
            day_number(&course_day(course.get("start")))
                .is_some_and(|start| (start - anchor).abs() <= 30)
        })
        .cloned()
        .collect();
    if group.is_empty() {
        courses.to_vec()
    } else {
        group
    }
}

pub(super) fn number(value: Option<&Value>) -> Option<f64> {
    let value = value?;
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|text| text.parse().ok()))
        .filter(|value| value.is_finite())
}

pub(super) fn url(path: &str) -> Result<Url, String> {
    if !path.starts_with("/api/") || path.contains("..") {
        return Err("思源学堂接口路径无效".into());
    }
    Url::parse(&format!("{BASE}{path}")).map_err(|_| "思源学堂接口地址无效".into())
}

/// The download blob redirects to the media host; only that exact HTTPS origin
/// is accepted, so a tampered response cannot point the download elsewhere.
/// Through WebVPN the redirect may be either the plain media URL or an already
/// mapped one, so the origin is checked after decoding and the request is sent
/// through the same mapping.
pub(super) fn media_url(location: &str, mode: AccessMode) -> Result<Url, String> {
    let url = Url::parse(location).map_err(|_| "附件地址无效")?;
    let original = if mode == AccessMode::Webvpn {
        network::original_url(&url).unwrap_or_else(|_| url.clone())
    } else {
        url
    };
    if original.scheme() != "https"
        || original.host_str() != Some(MEDIA_HOST)
        || original.port_or_known_default() != Some(443)
        || !original.username().is_empty()
        || original.password().is_some()
    {
        return Err("附件地址不受支持".into());
    }
    if mode == AccessMode::Webvpn {
        network::vpn_url(&original)
    } else {
        Ok(original)
    }
}

pub(super) fn player_url(value: &str) -> Option<String> {
    let url = Url::parse(value).ok()?;
    if url.scheme() == "https"
        && url.port_or_known_default() == Some(443)
        && url.host_str().is_some_and(|host| {
            host == PLAYER_HOST || host == "lms.xjtu.edu.cn" || host.ends_with(".xjtu.edu.cn")
        })
        && url.username().is_empty()
        && url.password().is_none()
    {
        Some(url.to_string())
    } else {
        None
    }
}

/// Presigned replay URLs must stay on the review host. Anything else is
/// dropped instead of being handed to the webview.
pub(super) fn replay_video(value: &Value) -> Option<ReplayVideo> {
    let address = value
        .get("download_url")
        .or_else(|| value.get("downloadUrl"))
        .and_then(Value::as_str)?;
    let url = Url::parse(address).ok()?;
    if url.scheme() != "https"
        || url.host_str() != Some(REVIEW_HOST)
        || url.port_or_known_default() != Some(443)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    Some(ReplayVideo {
        label: value
            .get("label")
            .or_else(|| value.get("name"))
            .and_then(Value::as_str)
            .filter(|label| !label.trim().is_empty())
            .unwrap_or("回放")
            .to_string(),
        size: value.get("size").and_then(Value::as_u64).unwrap_or(0),
        mute: value.get("mute").and_then(Value::as_bool).unwrap_or(false),
        best_audio: value
            .get("is_best_audio")
            .or_else(|| value.get("isBestAudio"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        download_url: url.to_string(),
    })
}

/// True when the school answered with its "session expired, go to /login"
/// payload. It arrives as HTTP 200, so status codes alone are not enough.
pub(super) fn login_expired(value: &Value) -> bool {
    if value.get("success").and_then(Value::as_bool) != Some(false) {
        return false;
    }
    let message = text(value.get("message"));
    value
        .get("url")
        .and_then(Value::as_str)
        .is_some_and(|url| url.contains("/login"))
        || message.contains("会话已经过期")
        || message.contains("重新登录")
}

/// The school hands back an absolute upload URL on the media host. Only the
/// exact origin and path shape observed from the site are accepted.
pub(super) fn upload_url(raw: &str, id: u64) -> Result<Url, String> {
    let address = Url::parse(raw).map_err(|_| "思源学堂返回的上传地址无效")?;
    if address.scheme() != "https"
        || address.host_str() != Some(MEDIA_HOST)
        || address.port_or_known_default() != Some(443)
        || !address.username().is_empty()
        || address.password().is_some()
        || address.path() != format!("/upload/file/{id}")
        || address.fragment().is_some()
    {
        return Err("思源学堂返回的上传地址不受支持".into());
    }
    Ok(address)
}

/// File types and locations that must never be uploaded through the Agent.
pub(super) fn file_policy(path: &Path) -> Result<(), String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("文件名无效")?;
    if name.is_empty() || name.chars().count() > 200 || name.chars().any(char::is_control) {
        return Err(format!("文件名无效：{name}"));
    }
    for component in path.components() {
        if let Component::Normal(part) = component {
            if matches!(
                part.to_str().unwrap_or_default(),
                ".ssh"
                    | ".gnupg"
                    | ".xjtu-launcher"
                    | ".aws"
                    | ".kube"
                    | ".docker"
                    | ".password-store"
                    | "Keychains"
            ) {
                return Err("出于安全考虑，不能上传系统凭据目录中的文件".into());
            }
        }
    }
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !UPLOAD_EXTENSIONS.contains(&extension.as_str()) {
        return Err(format!("不支持上传此类型的文件：{name}"));
    }
    Ok(())
}

pub(super) async fn resolve_files(paths: &[String]) -> Result<Vec<UploadFile>, String> {
    let mut files = Vec::new();
    let mut total = 0u64;
    for path in paths {
        let raw = Path::new(path);
        if !raw.is_absolute() {
            return Err(format!("请使用绝对路径：{path}"));
        }
        let link = tokio::fs::symlink_metadata(raw)
            .await
            .map_err(|_| format!("找不到文件：{path}"))?;
        if link.file_type().is_symlink() {
            return Err(format!("出于安全考虑，不能上传符号链接：{path}"));
        }
        if !link.is_file() {
            return Err(format!("只能上传普通文件：{path}"));
        }
        let canonical = tokio::fs::canonicalize(raw)
            .await
            .map_err(|_| format!("无法读取文件：{path}"))?;
        file_policy(&canonical)?;
        let metadata = tokio::fs::metadata(&canonical)
            .await
            .map_err(|_| format!("无法读取文件：{path}"))?;
        let size = metadata.len();
        if size == 0 {
            return Err(format!("文件为空：{path}"));
        }
        if size > MAX_UPLOAD {
            return Err(format!("单个文件不能超过 100 MB：{path}"));
        }
        total = total.checked_add(size).ok_or("文件总大小无效")?;
        if total > MAX_UPLOAD_TOTAL {
            return Err("一次上传的文件总大小不能超过 200 MB".into());
        }
        let name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or("文件名无效")?
            .to_string();
        files.push(UploadFile {
            path: canonical,
            name,
            size,
        });
    }
    Ok(files)
}

/// Pull a short human-readable reason out of the school's error payload.
pub(super) fn server_reason(value: &Value) -> String {
    let mut parts = Vec::new();
    for key in ["message", "error"] {
        let part = text(value.get(key));
        if !part.is_empty() {
            parts.push(part);
        }
    }
    if let Some(errors) = value.get("errors").and_then(Value::as_object) {
        for item in errors.values().take(3) {
            match item {
                Value::String(part) => parts.push(part.clone()),
                Value::Array(items) => {
                    if let Some(part) = items.iter().filter_map(Value::as_str).next() {
                        parts.push(part.to_string());
                    }
                }
                _ => {}
            }
        }
    }
    parts.join("；").chars().take(300).collect()
}

pub(super) fn course(value: &Value) -> Option<Value> {
    let id = value.get("id")?.as_i64()?;
    let year = text(value.pointer("/academic_year/name"));
    let term = text(value.pointer("/semester/real_name"));
    let term = if term.is_empty() {
        text(value.pointer("/semester/name"))
    } else {
        term
    };
    let instructors = value
        .get("instructors")
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .map(|item| text(item.get("name")))
                .filter(|name| !name.is_empty())
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    Some(json!({
        "id": id,
        "name": text(value.get("name")),
        "code": text(value.get("course_code")),
        "subjectCode": text(value.get("subject_code")),
        "type": text(value.get("course_type")),
        "termLabel": course_term(value),
        "credit": value.get("credit").and_then(Value::as_f64),
        "class": text(value.get("klass")),
        "department": text(value.pointer("/department/name")),
        "instructors": instructors,
        "year": year,
        "term": term,
        "start": text(value.get("start_date")),
        "end": text(value.get("end_date")),
        "published": value.pointer("/course_attributes/published").and_then(Value::as_bool).unwrap_or(true),
    }))
}

/// The label shown for a course's semester: the derived term when we have one,
/// otherwise whatever year/term the school did fill in.
pub(super) fn course_semester_label(course: &Value) -> String {
    let label = text(course.get("termLabel"));
    if !label.is_empty() {
        return label;
    }
    [text(course.get("year")), text(course.get("term"))]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The semester a course belongs to, as a folder-shaped label
/// (`2026-2027 秋季学期`). 思源学堂 usually leaves `semester.name` empty, but
/// the prefix of `course_code` is the semester code (`202620271…` = first
/// term). When that is missing the start date decides.
pub(super) fn course_term(value: &Value) -> String {
    let start = text(value.get("start_date"));
    let year = text(value.pointer("/academic_year/name"));
    let code = text(value.get("course_code"));
    let semester = text(value.pointer("/semester/code"));
    let mut ordinal = 0u8;
    let digits: String = year.chars().filter(char::is_ascii_digit).collect();
    if digits.len() == 8 && code.starts_with(&digits) {
        ordinal = code.as_bytes()[8].wrapping_sub(b'0');
    }
    if !(1..=3).contains(&ordinal) && semester.len() >= 9 {
        ordinal = semester
            .as_bytes()
            .last()
            .map(|byte| byte.wrapping_sub(b'0'))
            .unwrap_or(0);
    }
    let month = start.get(5..7).and_then(|part| part.parse::<u8>().ok());
    let start_year = start.get(..4).and_then(|part| part.parse::<i32>().ok());
    if !(1..=3).contains(&ordinal) {
        ordinal = match month {
            Some(8..=12) | Some(1) => 1,
            Some(2..=7) => 2,
            _ => 0,
        };
    }
    let year = if digits.len() == 8 {
        format!("{}-{}", &digits[..4], &digits[4..])
    } else if let Some(year) = start_year {
        match month {
            Some(1) => format!("{}-{}", year - 1, year),
            Some(month) if month >= 8 => format!("{year}-{}", year + 1),
            Some(_) => format!("{}-{year}", year - 1),
            None => String::new(),
        }
    } else {
        String::new()
    };
    let season = match ordinal {
        1 => "秋季",
        2 => "春季",
        3 => "夏季",
        _ => return String::new(),
    };
    if year.is_empty() {
        String::new()
    } else {
        format!("{year} {season}学期")
    }
}

/// The semester label carried by a 思源学堂 course code (`202620271…`:
/// semester code, then the course number). 待办 rows only carry the code, so
/// this is where their semester comes from; an unknown shape yields no label
/// rather than a guessed one.
pub(super) fn semester_label_from_code(code: &str) -> String {
    let bytes = code.as_bytes();
    if bytes.len() < 9 || !bytes[..9].iter().all(u8::is_ascii_digit) {
        return String::new();
    }
    let season = match bytes[8] {
        b'1' => "秋季",
        b'2' => "春季",
        b'3' => "夏季",
        _ => return String::new(),
    };
    format!("{}-{} {season}学期", &code[..4], &code[4..8])
}

/// The array in the school's todo answer. 思源学堂 web versions have answered
/// with `todo_list`, `todos`/`list` or wrapped it inside `data`, so accept the
/// shapes seen in probes instead of assuming one.
pub(super) fn todo_list(value: &Value) -> Option<&Vec<Value>> {
    if let Some(list) = value.as_array() {
        return Some(list);
    }
    for key in ["todo_list", "todos", "list", "items"] {
        if let Some(list) = value.get(key).and_then(Value::as_array) {
            return Some(list);
        }
    }
    value.get("data").and_then(todo_list)
}

/// Normalise the official todo list into the rows the 待办 page renders.
/// Nothing here infers submission state: an item is on the list because the
/// school still has it open, and `overdue` only means its deadline has passed.
pub(super) fn todo_rows(answer: &Value, now: &str) -> Result<Vec<Value>, String> {
    let list = todo_list(answer).ok_or("思源学堂待办列表格式已变化")?;
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    for item in list {
        let Some(id) = item.get("id").and_then(Value::as_u64).filter(|id| *id > 0) else {
            continue;
        };
        let kind = text(item.get("type"));
        if !kind.is_empty() && kind != "homework" {
            continue;
        }
        if !seen.insert(id) {
            continue;
        }
        let code = {
            let value = text(item.get("course_code"));
            if value.is_empty() {
                text(item.get("code"))
            } else {
                value
            }
        };
        let end = campus_time(item.get("end_time").or_else(|| item.get("endTime")));
        let overdue = !end.is_empty() && end.as_str() < now;
        rows.push(json!({
            "id": id,
            "courseId": item.get("course_id").and_then(Value::as_u64).unwrap_or(0),
            "course": text(item.get("course_name").or_else(|| item.get("courseName"))),
            "courseCode": code,
            "semester": semester_label_from_code(&code),
            "title": text(item.get("title")),
            "end": end,
            "state": if overdue { "overdue" } else { "todo" },
            "locked": item.get("is_locked").and_then(Value::as_bool).unwrap_or(false),
        }));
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
    Ok(rows)
}

/// The semester most todo items belong to, so the page header can name it even
/// when individual rows come from different terms.
pub(super) fn todo_semester(rows: &[Value]) -> String {
    let mut labels: BTreeMap<String, usize> = BTreeMap::new();
    for row in rows {
        let label = text(row.get("semester"));
        if !label.is_empty() {
            *labels.entry(label).or_insert(0) += 1;
        }
    }
    labels
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(label, _)| label)
        .unwrap_or_default()
}

pub(super) fn activity(value: &Value) -> Option<Value> {
    let id = value.get("id")?.as_i64()?;
    Some(json!({
        "id": id,
        "type": text(value.get("type")),
        "title": text(value.get("title")),
        "start": campus_time(value.get("start_time")),
        "end": campus_time(value.get("end_time")),
        "published": value.get("published").and_then(Value::as_bool).unwrap_or(true),
        "group": value.get("submit_by_group").and_then(Value::as_bool).unwrap_or(false),
        "closed": value.get("is_closed").and_then(Value::as_bool).unwrap_or(false),
        "submitCount": value.get("user_submit_count").and_then(Value::as_u64),
    }))
}

pub(super) fn submission(value: &Value) -> Option<Value> {
    let id = value.get("id")?.as_u64()?;
    if id == 0 {
        return None;
    }
    let files = |key: &str| {
        value
            .get(key)
            .and_then(Value::as_array)
            .map(|items| items.iter().filter_map(upload).collect::<Vec<_>>())
            .unwrap_or_default()
    };
    let correction = value
        .get("submission_correct")
        .filter(|item| item.is_object())
        .map(|item| {
            json!({
                "score": number(item.get("score")),
                "instructorScore": number(item.get("instructor_score")),
                "comment": plain_text(&text(item.get("comment"))),
                "updatedAt": campus_time(item.get("updated_at")),
                "files": item
                    .get("uploads")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().filter_map(upload).collect::<Vec<_>>())
                    .unwrap_or_default(),
            })
        });
    Some(json!({
        "id": id,
        "status": text(value.get("status")),
        "score": number(value.get("score")),
        "rubricScore": number(value.get("rubric_score")),
        "submittedAt": campus_time(value.get("submitted_at")),
        "updatedAt": campus_time(value.get("updated_at")),
        "createdAt": campus_time(value.get("created_at")),
        "latest": value.get("is_latest_version").and_then(Value::as_bool).unwrap_or(false),
        "resubmitted": value.get("is_resubmitted").and_then(Value::as_bool).unwrap_or(false),
        "canRetract": value.get("can_retract").and_then(Value::as_bool).unwrap_or(false),
        "mode": text(value.get("mode")),
        "comment": plain_text(&text(value.get("comment"))),
        "instructorComment": plain_text(&text(value.get("instructor_comment"))),
        "files": files("uploads"),
        "correction": correction,
    }))
}

pub(super) fn upload(value: &Value) -> Option<Value> {
    let id = value.get("id")?.as_u64()?;
    if id == 0 {
        return None;
    }
    Some(json!({
        "id": id,
        "name": text(value.get("name")),
        "size": value.get("size").and_then(Value::as_u64),
        "type": text(value.get("type")),
        "allowDownload": value.get("allow_download").and_then(Value::as_bool).unwrap_or(false),
    }))
}

pub(super) fn replay_code(value: &Value) -> String {
    value
        .pointer("/lesson_resource/properties/replay_code")
        .or_else(|| value.pointer("/data/external_live_detail/replay_id"))
        .map(|code| text(Some(code)))
        .unwrap_or_default()
}

pub(super) fn activity_detail(value: &Value) -> Value {
    let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
    let kind = text(value.get("type"));
    let data = value.get("data").cloned().unwrap_or(Value::Null);
    let external = data.get("external_live_detail");
    let uploads = value
        .get("uploads")
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(upload).collect::<Vec<_>>())
        .unwrap_or_default();
    json!({
        "id": id,
        "courseId": value.get("course_id").and_then(Value::as_u64),
        "type": kind,
        "title": text(value.get("title")),
        "start": campus_time(value.get("start_time")),
        "end": campus_time(value.get("end_time")),
        "published": value.get("published").and_then(Value::as_bool).unwrap_or(true),
        "closed": value.get("is_closed").and_then(Value::as_bool).unwrap_or(false),
        "resubmitOpen": value.get("is_resubmit_open").and_then(Value::as_bool).unwrap_or(false),
        "allowRetract": data.get("allow_retract").and_then(Value::as_bool).unwrap_or(false),
        "mode": text(data.get("mode")),
        "description": plain_text(&text(data.get("description"))),
        "uploads": uploads,
        "submitByGroup": value.get("submit_by_group").and_then(Value::as_bool).unwrap_or(false),
        "submitCount": value.get("user_submit_count").and_then(Value::as_u64),
        "submitTimes": value.get("submit_times").and_then(Value::as_u64),
        "averageScore": number(value.get("average_score")),
        "highestScore": number(value.get("highest_score")),
        "lowestScore": number(value.get("lowest_score")),
        "scoredCount": value.get("has_score_count").and_then(Value::as_u64),
        "lessonStart": campus_time(data.get("lesson_start")),
        "lessonEnd": campus_time(data.get("lesson_end")),
        "duration": data.get("duration").and_then(Value::as_u64),
        "replayCode": replay_code(value),
        "liveName": text(external.and_then(|live| live.get("name"))),
        "liveStart": campus_time(external.and_then(|live| live.get("start_time"))),
        "liveEnd": campus_time(external.and_then(|live| live.get("end_time"))),
        "player": "",
    })
}

/// Descriptions arrive as HTML. The launcher shows them as text, so convert
/// block boundaries to newlines and drop the markup.
pub(super) fn plain_text(html: &str) -> String {
    if html.is_empty() {
        return String::new();
    }
    let breaks = regex::Regex::new(r"(?i)<(br|/p|/div|/li|/tr|/h[1-6])\b[^>]*>").unwrap();
    let tags = regex::Regex::new(r"(?s)<[^>]*>").unwrap();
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
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}
