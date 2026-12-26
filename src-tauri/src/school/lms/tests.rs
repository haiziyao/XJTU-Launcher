use super::parse::*;
use super::*;

#[test]
fn expired_session_payload_is_recognised() {
    assert!(login_expired(&json!({
        "message": "您的会话已经过期，请重新登录",
        "success": false,
        "url": "/login"
    })));
    assert!(!login_expired(&json!({"courses": []})));
}

#[test]
fn utc_times_read_as_campus_time() {
    let at = |raw: &str| campus_time(Some(&json!(raw)));
    assert_eq!(at("2026-10-30T15:59:00Z"), "2026-10-30 23:59:00");
    assert_eq!(at("2026-10-30T15:59:00.000Z"), "2026-10-30 23:59:00");
    assert_eq!(at("2026-12-31T16:00:00Z"), "2027-01-01 00:00:00");
    assert_eq!(at("2024-02-28T16:30:00Z"), "2024-02-29 00:30:00");
    assert_eq!(at("2026-10-30T23:59:00+08:00"), "2026-10-30 23:59:00");
    assert_eq!(at("2026-10-30T10:59:00-0500"), "2026-10-30 23:59:00");
    // Zoneless or unparsable values are kept as the school sent them.
    assert_eq!(at("2026-10-30 23:59:00"), "2026-10-30 23:59:00");
    assert_eq!(at("2026-09-01"), "2026-09-01");
    assert_eq!(at("2026-13-01T00:00:00Z"), "2026-13-01T00:00:00Z");
    assert_eq!(campus_time(None), "");
}

#[test]
fn semester_labels_prefer_the_derived_term() {
    let derived = json!({"termLabel": "2026-2027 秋季学期", "year": "2026-2027", "term": ""});
    assert_eq!(course_semester_label(&derived), "2026-2027 秋季学期");
    let raw = json!({"termLabel": "", "year": "2026-2027", "term": "第一学期"});
    assert_eq!(course_semester_label(&raw), "2026-2027 · 第一学期");
    assert_eq!(course_semester_label(&json!({})), "");
}

#[test]
fn todo_rows_come_from_the_official_list_only() {
    let answer = json!({"todo_list": [
        {
            "id": 3,
            "course_id": 7,
            "course_name": "编译原理",
            "course_code": "202620271CO1101",
            "title": "作业三",
            "type": "homework",
            "end_time": "2026-11-20T15:59:59Z",
            "is_locked": false
        },
        {
            "id": 1,
            "course_id": 7,
            "course_name": "编译原理",
            "course_code": "202620271CO1101",
            "title": "作业一",
            "type": "homework",
            "end_time": "2026-11-01T00:00:00Z"
        },
        // Duplicates and non-homework entries must not reach 待办 twice.
        {"id": 3, "title": "作业三", "end_time": "2026-11-20T15:59:59Z"},
        {"id": 9, "title": "课程评价", "type": "evaluation"},
        {"title": "没有编号", "end_time": "2026-11-20T15:59:59Z"}
    ]});
    let rows = todo_rows(&answer, "2026-11-08 12:00:00").unwrap();
    assert_eq!(rows.len(), 2);
    // Sorted by deadline: the past one first, converted to campus time.
    assert_eq!(rows[0]["id"], 1);
    assert_eq!(rows[0]["end"], "2026-11-01 08:00:00");
    assert_eq!(rows[0]["state"], "overdue");
    assert_eq!(rows[1]["id"], 3);
    assert_eq!(rows[1]["end"], "2026-11-20 23:59:59");
    assert_eq!(rows[1]["state"], "todo");
    assert_eq!(rows[1]["semester"], "2026-2027 秋季学期");
    assert_eq!(rows[1]["course"], "编译原理");
    assert_eq!(todo_semester(&rows), "2026-2027 秋季学期");
    // An empty official list is a real answer: nothing left to submit.
    assert!(todo_rows(&json!({"todo_list": []}), "2026-11-08 12:00:00")
        .unwrap()
        .is_empty());
}

#[test]
fn todo_answers_may_wrap_the_list() {
    let item = json!({"id": 1, "title": "作业", "end_time": "2026-11-20T00:00:00Z"});
    for answer in [
        json!([item]),
        json!({"todos": [item]}),
        json!({"data": [item]}),
        json!({"data": {"todo_list": [item]}}),
    ] {
        assert_eq!(todo_rows(&answer, "2026-11-08 12:00:00").unwrap().len(), 1);
    }
    assert!(todo_rows(&json!({"message": "ok"}), "2026-11-08 12:00:00").is_err());
}

#[test]
fn semester_labels_come_from_the_course_code_prefix() {
    assert_eq!(
        semester_label_from_code("202620271CO1101"),
        "2026-2027 秋季学期"
    );
    assert_eq!(
        semester_label_from_code("202620272CO1101"),
        "2026-2027 春季学期"
    );
    assert_eq!(
        semester_label_from_code("202620273CO1101"),
        "2026-2027 夏季学期"
    );
    assert_eq!(semester_label_from_code("COMP45010502"), "");
    assert_eq!(semester_label_from_code(""), "");
}

#[test]
fn maps_courses_and_activities() {
    let mapped = course(&json!({
        "id": 12,
        "name": "操作系统",
        "course_code": "COMP3001",
        "course_type": "必修",
        "credit": 3.5,
        "instructors": [{"name": "王老师"}, {"name": ""}],
        "academic_year": {"name": "2025-2026"},
        "semester": {"name": "秋季", "real_name": "第一学期"},
        "department": {"name": "计算机学院"},
        "klass": "计算机2301",
        "course_attributes": {"published": true}
    }))
    .unwrap();
    assert_eq!(mapped["id"], 12);
    assert_eq!(mapped["term"], "第一学期");
    assert_eq!(mapped["instructors"], json!(["王老师"]));
    assert!(course(&json!({"name": "missing id"})).is_none());

    let brief = activity(&json!({
        "id": 3,
        "type": "homework",
        "title": "第一次作业",
        "end_time": "2026-10-30 23:59:00"
    }))
    .unwrap();
    assert_eq!(brief["type"], "homework");
    assert_eq!(brief["end"], "2026-10-30 23:59:00");
    assert!(activity(&json!({"title": "missing id"})).is_none());
}

#[test]
fn details_keep_uploads_scores_and_replays() {
    let detail = activity_detail(&json!({
        "id": 7,
        "course_id": 12,
        "type": "homework",
        "title": "实验一",
        "published": true,
        "end_time": "2026-10-30 23:59:00",
        "user_submit_count": 1,
        "submit_times": 2,
        "average_score": 86,
        "highest_score": null,
        "lowest_score": "61",
        "has_score_count": 20,
        "data": {"description": "<p>请阅读<b>实验手册</b></p><p>第二段</p>"},
        "uploads": [
            {"id": 5, "name": "手册.pdf", "size": 1024, "type": "document", "allow_download": true},
            {"id": 0, "name": "no id"}
        ]
    }));
    assert_eq!(detail["description"], "请阅读实验手册\n第二段");
    assert_eq!(detail["uploads"].as_array().unwrap().len(), 1);
    assert_eq!(detail["uploads"][0]["allowDownload"], true);
    assert_eq!(detail["submitCount"], 1);
    assert_eq!(detail["averageScore"], 86.0);
    assert_eq!(detail["lowestScore"], 61.0);
    assert!(detail["highestScore"].is_null());

    let lesson = activity_detail(&json!({
        "id": 9,
        "type": "lesson",
        "lesson_resource": {"properties": {"replay_code": 12345}},
        "data": {"lesson_start": "2026-09-01 08:00", "lesson_end": "2026-09-01 09:40", "duration": 6000}
    }));
    assert_eq!(lesson["replayCode"], "12345");
    assert_eq!(lesson["duration"], 6000);
}

#[test]
fn plain_text_drops_markup_but_keeps_lines() {
    assert_eq!(plain_text(""), "");
    assert_eq!(
        plain_text("<div>第一行<br/>第二行&nbsp;&amp;尾</div>"),
        "第一行\n第二行 &尾"
    );
    assert_eq!(plain_text("<img src='x'>文字"), "文字");
}

#[test]
fn submissions_are_flattened_for_the_agent() {
    let value = json!({
        "list": [
            {
                "id": 7,
                "status": "submitted",
                "score": 88,
                "comment": "<p>答案</p>",
                "instructor_comment": "不错",
                "submitted_at": "2026-10-01 10:00:00",
                "uploads": [{"id": 3, "name": "a.pdf", "size": 12}],
                "submission_correct": {
                    "score": 88,
                    "instructor_score": 90,
                    "comment": "<b>思路清晰</b>",
                    "uploads": []
                }
            },
            {"id": 0}
        ]
    });
    let list: Vec<_> = value["list"]
        .as_array()
        .expect("list")
        .iter()
        .filter_map(submission)
        .collect();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0]["comment"], "答案");
    assert_eq!(list[0]["instructorComment"], "不错");
    assert_eq!(list[0]["score"].as_f64(), Some(88.0));
    assert_eq!(list[0]["files"][0]["name"], "a.pdf");
    assert_eq!(list[0]["correction"]["comment"], "思路清晰");
    assert_eq!(
        list[0]["correction"]["instructorScore"].as_f64(),
        Some(90.0)
    );
}

#[test]
fn homework_requests_need_content_and_sane_limits() {
    let mut request = Homework {
        activity: 12,
        comment: "  ".into(),
        files: Vec::new(),
        draft: false,
    };
    assert!(request.validate().is_err());
    request.comment = "答案".into();
    assert!(request.validate().is_ok());
    request.activity = 0;
    assert!(request.validate().is_err());
    request.activity = 12;
    request.files = vec!["/tmp/a.pdf".into(); MAX_UPLOAD_FILES + 1];
    assert!(request.validate().is_err());
    request.files.clear();
    request.comment = "x".repeat(MAX_COMMENT + 1);
    assert!(request.validate().is_err());
}

#[test]
fn upload_addresses_are_limited_to_the_media_host() {
    for good in [
        "https://media.xjtu.edu.cn/upload/file/7678010",
        // The live site signs the upload with query parameters.
        "https://media.xjtu.edu.cn/upload/file/7678010?token=x&expires=1",
    ] {
        assert!(upload_url(good, 7_678_010).is_ok(), "{good}");
    }
    for bad in [
        "http://media.xjtu.edu.cn/upload/file/7678010",
        "https://media.xjtu.edu.cn.evil.test/upload/file/7678010",
        "https://u:p@media.xjtu.edu.cn/upload/file/7678010",
        "https://media.xjtu.edu.cn/upload/file/1",
        "https://media.xjtu.edu.cn/upload/file/7678010#fragment",
        "https://lms.xjtu.edu.cn/upload/file/7678010",
    ] {
        assert!(upload_url(bad, 7_678_010).is_err(), "{bad}");
    }
}

#[test]
fn file_policy_blocks_credentials_and_unknown_types() {
    for good in [
        "/tmp/homework.pdf",
        "/Users/student/Documents/report.DOCX",
        "/tmp/实验一.zip",
        "/tmp/main.rs",
    ] {
        assert!(file_policy(Path::new(good)).is_ok(), "{good}");
    }
    for bad in [
        "/Users/student/.ssh/id_ed25519",
        "/Users/student/.ssh/id_ed25519.pub",
        "/Users/student/.xjtu-launcher/auth.json",
        "/tmp/auth.json",
        "/tmp/.env",
        "/tmp/secret.pem",
        "/tmp/private.key",
        "/tmp/keychain.json",
    ] {
        assert!(file_policy(Path::new(bad)).is_err(), "{bad}");
    }
}

#[test]
fn server_reasons_are_short_and_useful() {
    assert_eq!(
        server_reason(&json!({"message": "作业已截止"})),
        "作业已截止"
    );
    assert_eq!(
        server_reason(&json!({"errors": {"uploads": ["文件类型不允许"]}})),
        "文件类型不允许"
    );
    assert!(
        server_reason(&json!({"errors": {"base": ["x".repeat(1000)]}}))
            .chars()
            .count()
            <= 300
    );
    assert!(server_reason(&json!({})).is_empty());
}

/// Manual probe: compares the school's official todo list with the
/// per-course overview, to find stale or incorrectly filtered homework.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_todos_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-todos-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    // The raw answer's keys are diagnostic only; the normalised rows below
    // are what the 待办 page actually shows.
    match client.get("/api/todos").await {
        Ok(value) => println!(
            "todos keys={:?}",
            value
                .as_object()
                .map(|object| object.keys().cloned().collect::<Vec<_>>())
        ),
        Err(error) => println!("todos error: {error}"),
    }
    match client.todos().await {
        Ok(value) => {
            let rows = value["items"].as_array().cloned().unwrap_or_default();
            println!("todos semester={} count={}", value["semester"], rows.len());
            for item in rows.iter().take(30) {
                println!(
                    "  id={} course={} title={} end={} state={}",
                    item["id"].as_u64().unwrap_or(0),
                    item["course"].as_str().unwrap_or(""),
                    item["title"].as_str().unwrap_or(""),
                    item["end"].as_str().unwrap_or(""),
                    item["state"].as_str().unwrap_or("")
                );
            }
        }
        Err(error) => println!("todos error: {error}"),
    }
    match client.overview().await {
        Ok(value) => {
            let rows = value["rows"].as_array().cloned().unwrap_or_default();
            println!("overview count={}", rows.len());
            for item in rows.iter().take(30) {
                println!(
                    "  id={} course={} title={} submitCount={}",
                    item["id"].as_u64().unwrap_or(0),
                    item["course"].as_str().unwrap_or(""),
                    item["title"].as_str().unwrap_or(""),
                    item["submitCount"].as_u64().unwrap_or(0)
                );
            }
        }
        Err(error) => println!("overview error: {error}"),
    }
}

/// Manual probe: resolves one real replay without printing tokens or URLs.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_replay_video_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies = match crate::auth::direct_login(
        LOGIN_URL,
        &account.username,
        &saved.0,
        "live-replay-probe",
    )
    .await
    {
        Ok(cookies) => cookies,
        Err(error) => {
            println!("login error: {error}");
            return;
        }
    };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    // Probe one lesson by id: XJTU_PROBE_ACTIVITY=1291505.
    let only = std::env::var("XJTU_PROBE_ACTIVITY")
        .ok()
        .and_then(|value| value.parse::<u64>().ok());
    let courses = client.courses().await.expect("courses");
    let courses = courses["courses"].as_array().cloned().unwrap_or_default();
    for course in courses.iter().take(8) {
        let course_id = course["id"].as_u64().unwrap_or(0);
        let Ok(list) = client.activities(course_id).await else {
            continue;
        };
        for item in list["activities"].as_array().cloned().unwrap_or_default() {
            if item["type"] != "lesson" {
                continue;
            }
            let id = item["id"].as_u64().unwrap_or(0);
            if only.is_some_and(|target| target != id) {
                continue;
            }
            let Ok(detail) = client.activity(id).await else {
                continue;
            };
            let replay = detail["replayCode"].as_str().unwrap_or("");
            if replay.is_empty() {
                continue;
            }
            let player = detail["player"].as_str().unwrap_or("");
            if player.is_empty() {
                continue;
            }
            println!(
                "lesson {id} replay={replay} title={}",
                detail["title"].as_str().unwrap_or("")
            );
            match client.replay_videos(id).await {
                Ok(found) => {
                    println!("videos={}", found.videos.len());
                    for video in &found.videos {
                        let host = Url::parse(&video.download_url)
                            .ok()
                            .and_then(|url| url.host_str().map(str::to_owned))
                            .unwrap_or_default();
                        println!(
                            "  label={} size={} mute={} best={} host={host} signed={}",
                            video.label,
                            video.size,
                            video.mute,
                            video.best_audio,
                            video.download_url.contains("X-Amz-Signature"),
                        );
                    }
                    if let Some(video) = found.videos.first() {
                        if let Ok(parsed) = Url::parse(&video.download_url) {
                            let probe = reqwest::Client::builder()
                                .timeout(std::time::Duration::from_secs(30))
                                .build()
                                .expect("probe client");
                            match probe
                                .get(parsed)
                                .header("Range", "bytes=0-65535")
                                .send()
                                .await
                            {
                                Ok(response) => println!(
                                    "range status={} type={:?} ranges={:?} cors={:?}",
                                    response.status(),
                                    response
                                        .headers()
                                        .get("content-type")
                                        .and_then(|v| v.to_str().ok()),
                                    response
                                        .headers()
                                        .get("accept-ranges")
                                        .and_then(|v| v.to_str().ok()),
                                    response
                                        .headers()
                                        .get("access-control-allow-origin")
                                        .and_then(|v| v.to_str().ok())
                                ),
                                Err(error) => println!("range error: {error}"),
                            }
                        }
                    }
                    return;
                }
                Err(error) => println!("replay error: {error}"),
            }
        }
    }
    println!("no replay found");
}

#[test]
fn media_and_player_urls_are_restricted() {
    let direct = "https://media.xjtu.edu.cn/download/file/abc";
    assert!(media_url(direct, AccessMode::Direct).is_ok());
    for bad in [
        "http://media.xjtu.edu.cn/download/file/abc",
        "https://media.xjtu.edu.cn.evil.test/file",
        "https://u:p@media.xjtu.edu.cn/file",
        "https://example.test/file",
    ] {
        assert!(media_url(bad, AccessMode::Direct).is_err(), "{bad}");
        assert!(media_url(bad, AccessMode::Webvpn).is_err(), "{bad}");
    }
    // Through WebVPN the plain redirect is mapped, and an already mapped
    // redirect is checked by decoding it back to the media host.
    let original = Url::parse(direct).unwrap();
    let mapped = network::vpn_url(&original).unwrap();
    for location in [direct, mapped.as_str()] {
        let resolved = media_url(location, AccessMode::Webvpn).unwrap();
        assert_eq!(resolved, mapped);
    }
    // A mapped URL for another host is still refused.
    let other = network::vpn_url(&Url::parse("https://lms.xjtu.edu.cn/a").unwrap()).unwrap();
    assert!(media_url(other.as_str(), AccessMode::Webvpn).is_err());
    assert!(
        player_url("https://rms-v5.xjtu.edu.cn/embed/lms/lesson-activity/a/detail?token=t")
            .is_some()
    );
    assert!(player_url("https://example.test/player").is_none());
    assert!(player_url("http://rms-v5.xjtu.edu.cn/player").is_none());
}

#[test]
fn replay_videos_stay_on_the_review_host() {
    let video = replay_video(&json!({
        "label": "INSTRUCTOR",
        "size": 960_000_000u64,
        "mute": false,
        "is_best_audio": true,
        "download_url": "https://review-class.xjtu.edu.cn/v/1.mp4?X-Amz-Signature=abc",
    }))
    .expect("accepted");
    assert_eq!(video.label, "INSTRUCTOR");
    assert_eq!(video.size, 960_000_000);
    assert!(video.best_audio);
    for bad in [
        json!({"download_url": "http://review-class.xjtu.edu.cn/a.mp4"}),
        json!({"download_url": "https://review-class.xjtu.edu.cn.evil.test/a.mp4"}),
        json!({"download_url": "https://u:p@review-class.xjtu.edu.cn/a.mp4"}),
        json!({"download_url": "https://example.test/a.mp4"}),
        json!({"download_url": "file:///etc/passwd"}),
        json!({"label": "missing url"}),
    ] {
        assert!(replay_video(&bad).is_none(), "{bad}");
    }
    let camel = replay_video(&json!({
        "downloadUrl": "https://review-class.xjtu.edu.cn/a.mp4",
        "isBestAudio": true,
        "name": "ENCODER",
    }))
    .expect("camel case accepted");
    assert_eq!(camel.label, "ENCODER");
    assert!(camel.best_audio);
}

/// Manual probe: builds a homework preview with a temporary text file. It
/// never uploads or submits anything.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never submits"]
async fn live_lms_homework_preview_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let courses = client.courses().await.expect("courses");
    let courses = courses["courses"].as_array().cloned().unwrap_or_default();
    for course in &courses {
        let course_id = course["id"].as_u64().unwrap_or(0);
        let Ok(list) = client.activities(course_id).await else {
            continue;
        };
        for item in list["activities"].as_array().cloned().unwrap_or_default() {
            if item["type"] != "homework" {
                continue;
            }
            let path = std::env::temp_dir().join("xjtu-launcher-preview-probe.txt");
            std::fs::write(&path, b"preview only").expect("probe file");
            let request = Homework {
                activity: item["id"].as_u64().unwrap_or(0),
                comment: "预览测试，不会提交".into(),
                files: vec![path.to_string_lossy().to_string()],
                draft: false,
            };
            let result = client.homework_preview(&request).await;
            let _ = std::fs::remove_file(&path);
            match result {
                Ok(value) => println!(
                    "preview activity={} title={} files={} confirm={}",
                    value["activity"],
                    value["title"].as_str().unwrap_or(""),
                    value["files"].as_array().map(Vec::len).unwrap_or(0),
                    value["confirmRequired"]
                ),
                Err(error) => println!("preview error: {error}"),
            }
            return;
        }
    }
    println!("no homework activity found");
}

/// Manual probe: uploads a one-byte text file and deletes it right away. It
/// never creates a submission.
#[tokio::test]
#[ignore = "live probe; writes a temporary upload to the school and removes it"]
async fn live_lms_upload_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let path = std::env::temp_dir().join("xjtu-launcher-upload-probe.txt");
    std::fs::write(&path, b"probe").expect("probe file");
    let files = resolve_files(&[path.to_string_lossy().to_string()])
        .await
        .expect("resolve");
    let uploaded = client.upload(&files[0]).await;
    let _ = std::fs::remove_file(&path);
    match uploaded {
        Ok(id) => {
            println!("upload id={id}");
            match client.get(&format!("/api/uploads/{id}?preview=true")).await {
                Ok(value) => println!(
                    "upload status={} name={} size={}",
                    text(value.get("status")),
                    text(value.get("name")),
                    value.get("size").and_then(Value::as_u64).unwrap_or(0)
                ),
                Err(error) => println!("upload lookup error: {error}"),
            }
            client.delete_upload(id).await;
            println!("deleted");
        }
        Err(error) => println!("upload error: {error}"),
    }
}

/// Manual probe: signs in with the saved account and reads only the course
/// count. It prints no cookies or password material.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_lms_session_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    println!("mode={:?}", account.mode);
    match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe").await
    {
        Ok(cookies) => {
            let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
            match client.courses().await {
                Ok(value) => {
                    let courses = value
                        .get("courses")
                        .and_then(Value::as_array)
                        .cloned()
                        .unwrap_or_default();
                    println!("courses={}", courses.len());
                    for course in courses.iter().take(3) {
                        let id = course.get("id").and_then(Value::as_u64).unwrap_or(0);
                        match client.activities(id).await {
                            Ok(value) => println!(
                                "course {id} activities={}",
                                value
                                    .get("activities")
                                    .and_then(Value::as_array)
                                    .map(Vec::len)
                                    .unwrap_or(0)
                            ),
                            Err(error) => println!("course {id} error: {error}"),
                        }
                    }
                }
                Err(error) => println!("courses error: {error}"),
            }
        }
        Err(error) => println!("login error: {error}"),
    }
}

/// Manual probe: discovers how to read the current user id and the
/// submission list for one homework. It prints counts and status only.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_lms_submissions_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let courses = client.courses().await.expect("courses");
    let courses = courses["courses"].as_array().cloned().unwrap_or_default();
    // Scan a few courses so a graded submission is likely to appear; print
    // only counts and field names, never submission text.
    for course in courses.iter().take(10) {
        let course_id = course["id"].as_u64().unwrap_or(0);
        let Ok(list) = client.activities(course_id).await else {
            continue;
        };
        for item in list["activities"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .filter(|item| item["type"] == "homework")
            .take(5)
        {
            let id = item["id"].as_u64().unwrap_or(0);
            match client.submissions(id).await {
                Ok(value) => {
                    let count = value["submissions"].as_array().map(Vec::len).unwrap_or(0);
                    println!(
                        "homework {id} group={} submissions={count}",
                        value["submitByGroup"]
                    );
                    if count > 0 {
                        println!(
                            "first submission keys={:?}",
                            value["submissions"][0]
                                .as_object()
                                .map(|object| object.keys().cloned().collect::<Vec<_>>())
                        );
                        return;
                    }
                }
                Err(error) => println!("homework {id} error: {error}"),
            }
        }
    }
    println!("no submitted homework found");
}

/// Manual probe: checks activity details, the replay URL and one real
/// attachment download. It prints no file contents or session material.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_lms_activity_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let courses = client.courses().await.expect("courses");
    let courses = courses["courses"].as_array().cloned().unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    let mut sample = None;
    for course in &courses {
        let id = course["id"].as_u64().unwrap_or(0);
        let Ok(list) = client.activities(id).await else {
            continue;
        };
        for item in list["activities"].as_array().cloned().unwrap_or_default() {
            let kind = item["type"].as_str().unwrap_or("").to_string();
            if seen.contains(&kind) {
                continue;
            }
            let id = item["id"].as_u64().unwrap_or(0);
            match client.activity(id).await {
                Ok(detail) => {
                    println!(
                        "{kind}: uploads={} desc={} replay={} player={}",
                        detail["uploads"].as_array().map(Vec::len).unwrap_or(0),
                        detail["description"].as_str().map(str::len).unwrap_or(0),
                        !detail["replayCode"].as_str().unwrap_or("").is_empty(),
                        !detail["player"].as_str().unwrap_or("").is_empty()
                    );
                    if sample.is_none() {
                        sample = detail["uploads"]
                            .as_array()
                            .and_then(|list| list.first())
                            .and_then(|upload| upload["id"].as_u64());
                    }
                    seen.insert(kind);
                }
                Err(error) => println!("{kind}: detail error {error}"),
            }
        }
    }
    if let Some(upload) = sample {
        let path = std::env::temp_dir().join("xjtu-lms-probe.bin");
        match client.save_file(upload, &path).await {
            Ok(bytes) => println!("saved={bytes}"),
            Err(error) => println!("save error: {error}"),
        }
        let _ = std::fs::remove_file(path);
    }
}

#[test]
fn course_group_prefers_running_dates_then_the_newest_cohort() {
    let course = |id: u64, start: &str, end: &str| json!({"id": id, "start": start, "end": end, "year": "2026-2027"});
    let ids = |group: Vec<Value>| {
        let mut ids = group
            .iter()
            .filter_map(|course| course["id"].as_u64())
            .collect::<Vec<_>>();
        ids.sort_unstable();
        ids
    };
    let running = vec![
        course(1, "2026-09-01", "2027-01-15"),
        course(2, "2025-09-08", ""),
        course(3, "2026-12-01", "2027-03-01"),
    ];
    assert_eq!(ids(current_course_group(&running, "2026-10-31")), [1]);
    // An open-ended course from the same term is part of the running group.
    let mixed = vec![
        course(1, "2026-09-01", "2027-01-15"),
        course(2, "2026-09-14", ""),
        course(3, "2025-02-17", ""),
    ];
    assert_eq!(ids(current_course_group(&mixed, "2026-10-31")), [1, 2]);

    // An empty end date is common; the newest start cohort wins.
    let open_ended = vec![
        course(1, "2025-02-17", ""),
        course(2, "2026-09-14", ""),
        course(3, "2026-09-16", ""),
        course(4, "2026-03-02", ""),
    ];
    assert_eq!(ids(current_course_group(&open_ended, "2026-10-31")), [2, 3]);

    // Before the term starts, show the nearest upcoming cohort rather than
    // everything (or a cohort a whole year further out).
    let upcoming = vec![
        course(1, "2027-03-01", ""),
        course(2, "2027-03-03", ""),
        course(3, "2027-09-06", ""),
    ];
    assert_eq!(ids(current_course_group(&upcoming, "2026-10-31")), [1, 2]);

    // Without any dates the aggregate has no better signal than all courses.
    let undated = vec![course(1, "", ""), course(2, "", "")];
    assert_eq!(ids(current_course_group(&undated, "2026-10-31")), [1, 2]);
    assert_eq!(day_number("1970-01-01"), Some(0));
    assert_eq!(day_number("2026-09-14"), Some(20_710));
    assert_eq!(day_number("not-a-date"), None);
}

/// Manual probe: prints how courses are labelled and dated, so the
/// current-semester rule can be checked without exposing course names.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_lms_course_dates_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let Ok(cookies) =
        crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe").await
    else {
        println!("login error");
        return;
    };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let all = client.courses().await.expect("courses");
    let all = all["courses"].as_array().cloned().unwrap_or_default();
    let mut cohorts: HashMap<(String, String, String, String), usize> = HashMap::new();
    for course in &all {
        let key = (
            text(course.get("year")),
            text(course.get("term")),
            text(course.get("start")),
            text(course.get("end")),
        );
        *cohorts.entry(key).or_insert(0) += 1;
    }
    let mut cohorts = cohorts.into_iter().collect::<Vec<_>>();
    cohorts.sort();
    println!("today={} courses={}", campus_today(), all.len());
    for ((year, term, start, end), count) in cohorts {
        println!("year={year:?} term={term:?} start={start:?} end={end:?} count={count}");
    }
}

/// Manual probe: checks that the current-semester aggregation returns
/// without scanning every course, and prints counts only.
#[tokio::test]
#[ignore = "live probe; reads the local account file and never prints secrets"]
async fn live_lms_aggregate_probe() {
    let home = std::env::var("HOME").expect("home");
    let directory = std::path::PathBuf::from(home).join(".xjtu-launcher");
    crate::vault::initialize(directory.clone()).expect("credential store");
    let book = crate::accounts::load(&directory.join("auth.json")).expect("account file");
    let account = book.active().expect("active account");
    let Some(saved) = account.password.as_ref() else {
        println!("no saved password");
        return;
    };
    let cookies =
        match crate::auth::direct_login(LOGIN_URL, &account.username, &saved.0, "live-lms-probe")
            .await
        {
            Ok(cookies) => cookies,
            Err(error) => {
                println!("login error: {error}");
                return;
            }
        };
    let client = Client::with_cookies(&cookies, AccessMode::Direct).expect("client");
    let all = client.courses().await.expect("courses");
    let all = all["courses"].as_array().cloned().unwrap_or_default();
    let today = campus_today();
    let current = current_course_group(&all, &today);
    println!(
        "today={today} courses={} current={}",
        all.len(),
        current.len()
    );
    for course in &current {
        println!(
            "current course id={} start={} end={}",
            course["id"], course["start"], course["end"]
        );
    }
    match client.overview().await {
        Ok(value) => {
            let files = value["files"].as_array().cloned().unwrap_or_default();
            let courses = files
                .iter()
                .filter_map(|file| file["courseId"].as_u64())
                .collect::<HashSet<_>>()
                .len();
            println!(
                "semester={} todos={} library files={} courses={courses} failed={}",
                value["semester"],
                value["rows"].as_array().map(Vec::len).unwrap_or(0),
                files.len(),
                value["failed"]
            );
        }
        Err(error) => println!("overview error: {error}"),
    }
}

#[test]
fn rejects_paths_outside_the_api() {
    assert!(url("/api/courses/1").is_ok());
    assert!(url("/user/index").is_err());
    assert!(url("/api/../admin").is_err());
}

#[tokio::test]
async fn read_only_course_post_retries_only_once_and_only_after_expiry() {
    use xjtu_login_core::Error;
    for (error, attempts) in [
        (Error::SessionExpired, 2),
        (Error::MfaRequired, 1),
        (Error::Transport, 1),
        (Error::IdentityMismatch, 1),
    ] {
        let mut calls = 0;
        let result = course_list_with_renewal(|| {
            calls += 1;
            std::future::ready(Err(error.clone()))
        })
        .await;
        assert_eq!(calls, attempts);
        assert_eq!(result.unwrap_err().to_string(), error.to_string());
    }
}
