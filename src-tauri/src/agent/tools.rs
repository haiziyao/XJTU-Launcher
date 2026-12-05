//! Tools the Agent can call: campus queries backed by the school adapters and
//! tools exposed by enabled MCP servers.
use crate::{mcp, school};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager};

/// Tool output above this size is truncated before it reaches the model.
const OUTPUT_LIMIT: usize = 24_000;

#[derive(Clone)]
pub enum Kind {
    Campus(&'static str),
    /// 资料库 index; read-only and never touches the network.
    Library,
    /// 资料库 one-file link or download; `download` writes to the download folder.
    LibraryFile {
        download: bool,
    },
    Mcp {
        server: mcp::Server,
        tool: String,
    },
}

#[derive(Clone)]
pub struct ToolDef {
    pub name: String,
    pub description: String,
    pub parameters: Value,
    pub kind: Kind,
}

#[derive(Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolInfo {
    pub name: String,
    pub description: String,
    pub source: String,
}

fn schema(properties: Value, required: &[&str]) -> Value {
    json!({ "type": "object", "properties": properties, "required": required, "additionalProperties": false })
}

fn campus(
    name: &'static str,
    description: &'static str,
    properties: Value,
    required: &[&str],
) -> ToolDef {
    ToolDef {
        name: name.into(),
        description: description.into(),
        parameters: schema(properties, required),
        kind: Kind::Campus(name),
    }
}

fn choice(values: &[&str], description: &str) -> Value {
    json!({ "type": "string", "enum": values, "description": description })
}

/// One read-only tool per domain. `action` selects the query; the write tools
/// (`campus_timetable_edit`, `campus_evaluations_submit`, `campus_lms_submit`)
/// stay separate so they can be disabled on the local MCP endpoint without
/// hiding read access.
pub fn builtin() -> Vec<ToolDef> {
    let term =
        json!({ "type": "string", "description": "学期，例如 2025-2026-1；留空使用当前学期" });
    let page = json!({ "type": "integer", "minimum": 1, "maximum": 500, "description": "页码，从 1 开始" });
    let date = json!({ "type": "string", "description": "日期，格式 YYYY-MM-DD" });
    vec![
        campus(
            "campus_timetable",
            "查询课表。action=current（默认）返回当前学期课程；action=customizations 列出本机对课表的修改：改过的教务课程、隐藏的课程和自建课程。",
            json!({
                "action": choice(&["current", "customizations"], "current 查当前课表；customizations 查本机课表修改"),
                "semester": { "type": "string", "description": "customizations 可选，默认当前已同步的学期" }
            }),
            &[],
        ),
        campus(
            "campus_timetable_edit",
            "修改课表（写操作，只影响本机）。save 新增自建课程或修改现有课程；hide 隐藏课程；reset 恢复默认或删除自建课程。先不带 confirm 调用查看预览，用户明确同意后再带 confirm=true。先查 campus_timetable 的 action=current 拿课程 id。",
            json!({
                "action": {
                    "type": "string",
                    "enum": ["save", "hide", "reset"],
                    "description": "save 新增或修改；hide 隐藏；reset 恢复默认或删除自建课程"
                },
                "id": { "type": "string", "description": "campus_timetable 返回的课程 id；action=save 且新增自建课程时省略" },
                "semester": { "type": "string", "description": "可选，默认当前已同步的学期" },
                "course": {
                    "type": "object",
                    "description": "save 时的课程内容",
                    "properties": {
                        "name": { "type": "string", "description": "课程名称" },
                        "teacher": { "type": "string", "description": "教师，可留空" },
                        "location": { "type": "string", "description": "地点，可留空" },
                        "day": { "type": "integer", "minimum": 1, "maximum": 7, "description": "星期，1 为周一" },
                        "start": { "type": "integer", "minimum": 1, "maximum": 20, "description": "开始节次" },
                        "end": { "type": "integer", "minimum": 1, "maximum": 20, "description": "结束节次" },
                        "weeks": { "description": "周次，例如 1-16 或 1-8,10-16；也可传周次数组", "oneOf": [{ "type": "string" }, { "type": "array", "items": { "type": "integer" } }] },
                        "color": { "type": "integer", "minimum": 0, "maximum": 5, "description": "颜色编号 0-5，省略时按名称取色" }
                    },
                    "required": ["name", "day", "start", "end", "weeks"],
                    "additionalProperties": false
                },
                "confirm": { "type": "boolean", "description": "默认 false，只返回预览；用户明确同意后才设为 true" }
            }),
            &["action"],
        ),
        campus(
            "campus_academic",
            "教务查询。action=terms 列出可选学期；grades 查询本科成绩；exams 查询考试安排；calendar 查询校历；profile 查询学籍档案；courses 按名称查询全校课程（需要 name 和 campus）。",
            json!({
                "action": choice(&["terms", "grades", "exams", "calendar", "profile", "courses"], "要查询的内容"),
                "term": term,
                "name": { "type": "string", "description": "courses 必填，课程名称关键词" },
                "campus": { "type": "string", "description": "courses 必填，校区" }
            }),
            &["action"],
        ),
        campus(
            "campus_attendance",
            "考勤查询。action=streams 查询考勤流水，start / end 可选；action=records 按日期范围查询课程考勤，需要 start 和 end。",
            json!({
                "action": choice(&["streams", "records"], "streams 查流水；records 按日期查课程考勤"),
                "start": date,
                "end": date,
                "page": page
            }),
            &["action"],
        ),
        campus(
            "campus_card",
            "校园卡查询。action=balance（默认）查询余额；action=transactions 查询流水（需要 start 和 end）。",
            json!({
                "action": choice(&["balance", "transactions"], "balance 查余额；transactions 查流水"),
                "start": date,
                "end": date,
                "page": page
            }),
            &[],
        ),
        campus(
            "campus_fitness",
            "体测查询。action=overview（默认）查询体测概览；action=score 查询某一学年成绩（需要 year）。",
            json!({
                "action": choice(&["overview", "score"], "overview 查概览；score 查某一学年成绩"),
                "year": { "type": "string", "description": "score 必填，学年，例如 2024-2025" }
            }),
            &[],
        ),
        campus(
            "campus_fitness_booking",
            "体测预约查询。action=plan 返回预约计划、场地与可预约说明；action=slots 查询指定计划与场地的可预约时段（需要 date、plan、location）；action=tips 返回预约须知（需要 school）。这里只读，不创建预约。",
            json!({
                "action": choice(&["plan", "slots", "tips"], "plan 查计划；slots 查时段；tips 查须知"),
                "date": date,
                "plan": { "type": "string", "description": "slots 必填，计划编号，来自 action=plan" },
                "location": { "type": "string", "description": "slots 必填，场地编号，来自 action=plan" },
                "school": { "type": "string", "description": "tips 必填，学校编号，来自 action=plan" }
            }),
            &["action"],
        ),
        campus(
            "campus_venue_book",
            "提交场馆预约（写操作）。默认只回显参数；用户看到预览并明确要求预约后，再带 confirm=true。场馆要求验证码时会返回 needsCaptcha，此时请让用户在应用内完成验证码。",
            json!({
                "venue": { "type": "integer", "minimum": 1, "description": "场馆编号，来自 campus_venues" },
                "stocks": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 8,
                    "items": { "type": "integer", "minimum": 1 },
                    "description": "时段库存编号，来自 campus_venues 的 slots"
                },
                "captcha": { "type": "string", "description": "验证码；没有要求时留空" },
                "confirm": { "type": "boolean", "description": "默认 false；用户明确确认预约时设为 true" }
            }),
            &["venue", "stocks"],
        ),
        campus(
            "campus_fitness_appoint",
            "提交体测预约（写操作）。默认只回显参数，不请求学校；用户看到预览并明确要求预约后，再带 confirm=true。结果不明时不要自动重试。",
            json!({
                "classId": { "type": "string", "description": "场次编号，来自 campus_fitness_booking 的 slots" },
                "classTime": { "type": "string", "description": "场次日期，例如 2026-11-28" },
                "locationId": { "type": "string", "description": "场地编号，来自 plan 的 plan_class" },
                "confirm": { "type": "boolean", "description": "默认 false；用户明确确认预约时设为 true" }
            }),
            &["classId", "classTime", "locationId"],
        ),
        campus(
            "campus_fitness_cancel",
            "取消体测预约（写操作，不可撤回）。默认只回显参数；用户明确要求取消后，再带 confirm=true。结果不明时提示刷新学校状态，不要重试。",
            json!({
                "classId": { "type": "string", "description": "场次编号" },
                "classTime": { "type": "string", "description": "场次日期" },
                "locationId": { "type": "string", "description": "场地编号" },
                "confirm": { "type": "boolean", "description": "默认 false；用户明确确认取消时设为 true" }
            }),
            &["classId", "classTime", "locationId"],
        ),
        campus(
            "campus_run",
            "乐跑数据。action=terms 列出有记录的学期；term 查某个学期（不传 term 用最新学期）；detail 查该学期的跑步记录；rules 查规则文本。recent 尚未确认，会返回说明。",
            json!({
                "action": choice(&["terms", "term", "recent", "detail", "rules"], "要查询的乐跑数据"),
                "term": { "type": "string", "description": "term 可选，学期编号，来自 action=terms" }
            }),
            &["action"],
        ),
        campus(
            "campus_sports_course",
            "体育课。action=score（默认）查体育课成绩；action=homework 查某门体育课的作业（需要 course）。",
            json!({
                "action": choice(&["score", "homework"], "score 查成绩；homework 查作业"),
                "course": { "type": "string", "description": "homework 必填，课程编号" }
            }),
            &[],
        ),
        campus(
            "campus_classroom",
            "教室查询。action=options 列出自习教室查询可用的校区和楼宇；action=rooms 查询空闲教室（需要 campus、building、date、start、end）。",
            json!({
                "action": choice(&["options", "rooms"], "options 查可选校区楼宇；rooms 查空闲教室"),
                "campus": { "type": "string", "description": "rooms 必填，校区" },
                "building": { "type": "string", "description": "rooms 必填，楼宇，来自 action=options" },
                "date": date,
                "start": { "type": "integer", "minimum": 1, "maximum": 14, "description": "rooms 必填，开始节次" },
                "end": { "type": "integer", "minimum": 1, "maximum": 14, "description": "rooms 必填，结束节次" }
            }),
            &["action"],
        ),
        campus(
            "campus_evaluation",
            "评教。action=list（默认）列出教学评价（只读）；action=preview 自动填写待评问卷并生成预览（不会提交）。ids 来自 list 返回的问卷 id；rank 1 最高、5 最低；comments 可按问卷编号为每位老师单独设置文字评语。",
            json!({
                "action": choice(&["list", "preview"], "list 查评教列表；preview 生成预览"),
                "term": term,
                "finished": { "type": "boolean", "description": "list 可选，true 查看已评，false 查看待评" },
                "ids": {
                    "type": "array",
                    "minItems": 1,
                    "maxItems": 32,
                    "items": { "type": "string" },
                    "description": "preview 必填，问卷编号列表，来自 action=list"
                },
                "rank": { "type": "integer", "minimum": 1, "maximum": 5, "description": "preview 可选，评分档位，1 最高、5 最低，默认 2" },
                "comment": { "type": "string", "description": "preview 可选，默认文字评语，用于所有必填文字题" },
                "comments": {
                    "type": "object",
                    "additionalProperties": { "type": "string" },
                    "description": "preview 可选，按问卷编号覆盖该老师的文字评语"
                }
            }),
            &[],
        ),
        campus(
            "campus_evaluations_submit",
            "提交已经生成的评教预览（写操作）。只有用户看到预览并明确要求提交时才带 confirm=true；结果不明的问卷不会被自动重试。",
            json!({
                "previewId": { "type": "string", "description": "campus_evaluation 的 action=preview 返回的 id" },
                "confirm": { "type": "boolean", "description": "默认 false；用户明确确认提交时设为 true" }
            }),
            &["previewId"],
        ),
        campus(
            "campus_notices",
            "校园通知。action=channels 列出可读取的栏目（教务处、学生处、研究生院、网络信息中心）；action=list（默认）读取某个栏目最近发布的公告（需要 channel）。",
            json!({
                "action": choice(&["channels", "list"], "channels 列栏目；list 读公告"),
                "channel": { "type": "string", "description": "list 必填，栏目编号，来自 action=channels" },
                "limit": { "type": "integer", "minimum": 1, "maximum": 50, "description": "list 可选，最多返回条数，默认 20" }
            }),
            &[],
        ),
        campus(
            "campus_faculty",
            "教师信息。按姓名查询学校教师主页的公开资料：职称、院系、研究方向、办公室、邮箱与主页地址。",
            json!({
                "name": { "type": "string", "description": "教师姓名，可以是部分姓名" },
                "page": { "type": "integer", "minimum": 0, "maximum": 200, "description": "页码，从 0 开始，默认 0" }
            }),
            &["name"],
        ),
        campus(
            "campus_textbooks",
            "教材查询。按课程、书名或 ISBN 搜索教材中心，返回书名、作者、ISBN 与来源。",
            json!({
                "keyword": { "type": "string", "description": "课程名、书名或 ISBN" },
                "page": { "type": "integer", "minimum": 1, "maximum": 100, "description": "页码，默认 1" }
            }),
            &["keyword"],
        ),
        campus(
            "campus_coupons",
            "加餐券。action=list（默认）列出我的加餐券；action=detail 查看一张券的详情（需要 cardId）。",
            json!({
                "action": choice(&["list", "detail"], "list 列券；detail 查详情"),
                "cardId": { "type": "string", "description": "detail 必填，券编号，来自 list" }
            }),
            &[],
        ),
        campus(
            "campus_leave",
            "请假。action=window 查学期窗口；action=list 查我的请假申请（需要 page，可选 status）。",
            json!({
                "action": choice(&["window", "list"], "window 查学期；list 查申请"),
                "page": page,
                "status": { "type": "string", "description": "list 可选，状态筛选" }
            }),
            &[],
        ),
        campus(
            "campus_leave_apply",
            "提交请假申请（写操作）。默认只预览流程，不提交；用户明确确认后带 confirm=true。",
            json!({
                "leaveType": choice(&["SICK", "PERSONAL"], "SICK 病假；PERSONAL 事假"),
                "startTime": { "type": "string", "description": "开始时间，YYYY-MM-DDTHH:mm" },
                "endTime": { "type": "string", "description": "结束时间，YYYY-MM-DDTHH:mm" },
                "reason": { "type": "string", "description": "请假事由" },
                "destination": { "type": "string", "description": "去向，可选" },
                "contactPhone": { "type": "string", "description": "联系电话，可选" },
                "confirm": { "type": "boolean", "description": "默认 false；用户明确确认时 true" }
            }),
            &["leaveType", "startTime", "endTime", "reason"],
        ),
        campus(
            "campus_leave_withdraw",
            "撤回请假申请（写操作）。默认只回显，确认后提交；结果不明不重试。",
            json!({
                "id": { "type": "string", "description": "请假编号" },
                "confirm": { "type": "boolean", "description": "默认 false" }
            }),
            &["id"],
        ),
        campus(
            "campus_leave_cancel",
            "销假（写操作）。默认只回显，确认后提交；结果不明不重试。",
            json!({
                "id": { "type": "string", "description": "请假编号" },
                "confirm": { "type": "boolean", "description": "默认 false" }
            }),
            &["id"],
        ),
        campus(
            "campus_portal",
            "门户待办与消息。action=todos 查待办（page 从 1 开始）；action=messages 查消息（page 从 0 开始）。需要一网通办令牌。",
            json!({
                "action": choice(&["todos", "messages"], "todos 查待办；messages 查消息"),
                "page": page
            }),
            &["action"],
        ),
        campus(
            "campus_library_booking",
            "图书馆预约查询。action=my（默认）查我的预约；action=seats 查某楼层区域的座位（需要 floor、area）。",
            json!({
                "action": choice(&["my", "seats"], "my 查我的预约；seats 查座位"),
                "floor": { "type": "string", "description": "seats 必填，楼层" },
                "area": { "type": "string", "description": "seats 必填，区域" }
            }),
            &[],
        ),
        campus(
            "campus_library_book",
            "预约图书馆座位（写操作）。默认只回显，确认后提交。",
            json!({
                "seat": { "type": "string", "description": "座位编号" },
                "area": { "type": "string", "description": "区域编号" },
                "confirm": { "type": "boolean", "description": "默认 false" }
            }),
            &["seat", "area"],
        ),
        campus(
            "campus_library_change",
            "图书馆换座（写操作）。默认只回显，确认后提交。",
            json!({
                "seat": { "type": "string", "description": "新座位编号" },
                "area": { "type": "string", "description": "区域编号" },
                "confirm": { "type": "boolean", "description": "默认 false" }
            }),
            &["seat", "area"],
        ),
        campus(
            "campus_library_action",
            "图书馆预约动作（写操作）：checkin、leave、return、cancel。默认只回显，确认后提交。",
            json!({
                "kind": choice(&["checkin", "leave", "return", "cancel"], "动作"),
                "reserveId": { "type": "string", "description": "预约编号" },
                "confirm": { "type": "boolean", "description": "默认 false" }
            }),
            &["kind", "reserveId"],
        ),
        campus(
            "campus_gste",
            "研究生评教列表（只读）。只有研究生账号可用。",
            json!({}),
            &[],
        ),
        campus(
            "campus_yellowpage",
            "校园黄页。返回学校各部门分类与电话，用于查找办事地点和联系电话。",
            json!({}),
            &[],
        ),
        campus(
            "campus_bus",
            "校车查询。返回某一天的班车线路、发车时间、起终点、余座与途经站点；不包含预约。",
            json!({
                "date": date
            }),
            &["date"],
        ),
        campus(
            "campus_lms",
            "思源学堂（只读）。action=todos 返回学校官方待办（仍未提交、未截止的作业），是判断“是否已交”的唯一来源；overview 返回本学期课程资料（含可下载附件的 upload 编号）与逐课程扫描的作业，后者不能用来判断是否已交；courses 列出课程；activities 列出某门课程的活动（需要 course）；activity 查看活动详情（需要 activity）；submissions 查看某次作业的我的提交记录（需要 activity）。",
            json!({
                "action": choice(&["todos", "overview", "courses", "activities", "activity", "submissions"], "要查询的内容"),
                "course": { "type": "integer", "minimum": 1, "description": "activities 必填，课程编号，来自 action=courses" },
                "activity": { "type": "integer", "minimum": 1, "description": "activity / submissions 必填，活动编号，来自 action=activities" }
            }),
            &["action"],
        ),
        campus(
            "campus_lms_download",
            "把思源学堂的课程资料附件下载到本机可见的下载文件夹（默认 `~/Documents/xjtu-launcher-file/download`，可在应用设置中改位置），重名时自动加序号，不会覆盖已有文件。upload 与 name 来自 campus_lms 的 action=overview 返回的 files[].file。只下载用户明确要求、且本人有权访问的附件；不要批量抓取课程内容。",
            json!({
                "upload": { "type": "integer", "minimum": 1, "description": "附件编号，来自 campus_lms 的 action=overview 中 files[].file.id" },
                "name": { "type": "string", "description": "保存用的文件名，来自同一个 file.name；只取文件名，不带路径" }
            }),
            &["upload", "name"],
        ),
        campus(
            "campus_lms_submit",
            "提交思源学堂作业（写操作）。默认只返回预览，不上传也不提交；预览中核对课程、作业、文件与截止状态，并向用户复述确认后，用户明确要求提交时才带 confirm=true 再次调用。可以不选文件、只提交 comment 文字；文件最多 10 个，单个 100 MB、合计 200 MB，仅支持常见文档、代码和媒体类型。文件必须是用户明确指定的本地绝对路径。能否提交（含补交）以思源学堂的答复为准：本工具不做本地截止判断，学校拒绝时返回它给出的原因。不要重试结果不明的提交。",
            json!({
                "activity": { "type": "integer", "minimum": 1, "description": "作业活动编号，来自 campus_lms 的 action=activities" },
                "comment": { "type": "string", "description": "文字答案或作业说明；不传文件时必须提供" },
                "files": {
                    "type": "array",
                    "maxItems": 10,
                    "items": { "type": "string" },
                    "description": "要上传的本地文件绝对路径，只用用户明确指定且已核对的文件；可以留空只交文字"
                },
                "draft": { "type": "boolean", "description": "true 保存为草稿；false 正式提交，默认 false" },
                "confirm": { "type": "boolean", "description": "默认 false，只预览；用户明确要求提交且预览无误时设为 true" }
            }),
            &["activity"],
        ),
        campus(
            "campus_lms_drive",
            "思源网盘（个人资源库，只读）。action=list（默认）按文件夹列出资源，返回 id、名称、大小、isFolder、kind（分片文件为 chunked）、parentId 与分页总数；action=storage 返回已用 / 分配容量；action=limits 返回上传类型与大小限制；action=references 返回某个文件被哪些课程作业或公告引用（需要 uploadId）；action=webdav 返回本机 WebDAV 网关状态。上传、新建、重命名、删除用 campus_lms_drive_edit，下载用 campus_lms_drive_download。",
            json!({
                "action": choice(&["list", "storage", "limits", "references", "webdav"], "要查询的内容"),
                "parentId": { "type": "integer", "minimum": 0, "description": "list 可选，文件夹 id；根目录传 0 或省略" },
                "keyword": { "type": "string", "description": "list 可选，按文件名搜索" },
                "kind": choice(&["all", "document", "image", "video", "audio", "other"], "list 可选，按类型筛选"),
                "page": { "type": "integer", "minimum": 1, "maximum": 500, "description": "list 可选，页码，从 1 开始" },
                "pageSize": { "type": "integer", "minimum": 1, "maximum": 100, "description": "list 可选，每页条数，默认 50" },
                "sort": choice(&["created_at", "updated_at", "name", "size"], "list 可选，排序字段"),
                "reverse": { "type": "boolean", "description": "list 可选，是否倒序；默认按上传时间倒序" },
                "uploadId": { "type": "integer", "minimum": 1, "description": "references 必填，文件编号，来自 list 的 id" }
            }),
            &[],
        ),
        campus(
            "campus_lms_drive_download",
            "把思源网盘里的文件下载到本机可见的下载文件夹（默认 `~/Documents/xjtu-launcher-file/download`，重名自动加序号）。分片文件会按清单合并成一个完整文件。uploadId、name、parentId 来自 campus_lms_drive 的 list；kind=chunked 的分片行把 chunked 设为 true。只下载用户明确要求且本人有权访问的文件，不要批量抓取。",
            json!({
                "uploadId": { "type": "integer", "minimum": 1, "description": "文件编号，来自 campus_lms_drive 的 list" },
                "name": { "type": "string", "description": "保存用的文件名，来自 list 的 name；只取文件名，不带路径" },
                "chunked": { "type": "boolean", "description": "list 中 kind=chunked 时传 true；普通文件省略" },
                "parentId": { "type": "integer", "minimum": 0, "description": "文件所在文件夹 id，来自 list 的 parentId；根目录省略" }
            }),
            &["uploadId", "name"],
        ),
        campus(
            "campus_lms_drive_edit",
            "修改思源网盘（写操作）。默认只返回预览，不上传、不新建、不改名、不删除；把预览向用户复述，用户明确要求后再带 confirm=true 调用。action=upload 把用户明确指定的本地绝对路径上传到 parentId；mkdir 新建文件夹；rename 修改 uploadId 的名称（分片文件不支持）；delete 删除文件或文件夹（分片会整组删除）。不要重试结果不明的写操作。",
            json!({
                "action": {
                    "type": "string",
                    "enum": ["upload", "mkdir", "rename", "delete"],
                    "description": "要执行的操作"
                },
                "parentId": { "type": "integer", "minimum": 0, "description": "upload / mkdir 的上级文件夹 id；根目录省略" },
                "path": { "type": "string", "description": "upload 必填，本地文件绝对路径，只用用户明确指定的文件" },
                "uploadId": { "type": "integer", "minimum": 1, "description": "rename / delete 必填，文件编号，来自 list" },
                "name": { "type": "string", "description": "mkdir 必填，新文件夹名称；rename 必填，新名称（不含扩展名）" },
                "chunked": { "type": "boolean", "description": "delete 可选：list 中 kind=chunked 时传 true，整组删除" },
                "confirm": { "type": "boolean", "description": "默认 false，只预览；用户明确同意后才设为 true" }
            }),
            &["action"],
        ),
        campus(
            "campus_library",
            "图书馆。action=floors（默认）列出可选楼层；areas 列出某楼层区域（需要 floor）；seats 查询某区域当前可选座位（需要 area）。",
            json!({
                "action": choice(&["floors", "areas", "seats"], "要查询的内容"),
                "floor": { "type": "string", "description": "areas 必填，楼层编号，来自 action=floors" },
                "area": { "type": "string", "description": "seats 必填，区域编号，来自 action=areas" }
            }),
            &[],
        ),
        campus(
            "campus_venues",
            "场馆。action=list（默认）列出可预约的场馆；slots 查询某场馆某日期的可预约时段（需要 venue 和 date）；orders 查询我的场馆预约记录。",
            json!({
                "action": choice(&["list", "slots", "orders"], "要查询的内容"),
                "venue": { "type": "integer", "minimum": 1, "description": "slots 必填，场馆编号，来自 action=list" },
                "date": date
            }),
            &[],
        ),
        campus(
            "workbench_files",
            "工作台（用户自己的文件夹，只读）。action=overview 返回文件夹树、已同步的学期与课程作业；folder 列出某个文件夹内的文件（需要 folder，根目录传空字符串）；search 按文件名、作业、标签、备注或文件夹路径搜索（需要 query）。路径都是工作台内的相对路径，例如 2026-2027 秋季学期/计算机网络/答案.md。",
            json!({
                "action": choice(&["overview", "folder", "search"], "要查询的内容"),
                "folder": { "type": "string", "description": "folder 必填，工作台内的文件夹路径；根目录传空字符串" },
                "query": { "type": "string", "description": "search 必填，搜索关键词" }
            }),
            &["action"],
        ),
        campus(
            "workbench_edit",
            "修改工作台（写操作）。默认只返回预览，不复制、不保存、不删除；把预览向用户复述，用户明确要求后再带 confirm=true 调用。import 把用户指定的本地绝对路径复制进 folder；mkdir 在 folder 下新建 name；update 修改 path 的作业绑定、标签或备注；delete 永久删除 path（删后应用内无法恢复）。",
            json!({
                "action": {
                    "type": "string",
                    "enum": ["import", "mkdir", "update", "delete"],
                    "description": "import 复制文件；mkdir 新建文件夹；update 修改绑定；delete 删除文件"
                },
                "folder": { "type": "string", "description": "import / mkdir 的工作台相对路径；根目录传空字符串" },
                "name": { "type": "string", "description": "mkdir 必填，新文件夹名称" },
                "paths": {
                    "type": "array",
                    "maxItems": 32,
                    "items": { "type": "string" },
                    "description": "import 必填，用户明确指定的本地文件绝对路径"
                },
                "path": { "type": "string", "description": "update / delete 必填，工作台内的文件相对路径，来自 workbench_files" },
                "assignment": { "type": "string", "description": "update 可选，绑定的作业名称" },
                "activityId": { "type": "integer", "minimum": 1, "description": "update 可选，思源学堂作业活动编号" },
                "tags": { "type": "array", "maxItems": 8, "items": { "type": "string" }, "description": "update 可选，最多 8 个标签" },
                "note": { "type": "string", "description": "update 可选，备注" },
                "confirm": { "type": "boolean", "description": "默认 false，只预览；用户明确同意后才设为 true" }
            }),
            &["action"],
        ),
        ToolDef {
            name: "library_search".into(),
            description: "资料库索引。按文件名、目录名搜索所有已同步的资料源（目前是仲英学辅），返回文件名、描述、来源、类型、大小、下载方式和 id。预览与下载分别用 library_preview、library_download；索引未下载时提示用户先在资料库页面刷新。".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "搜索关键词，空格分隔多个词，每个词都要命中文件名或目录名；留空列出全部" },
                    "source": { "type": "string", "description": "只在这个来源里搜索，例如 zyxf；留空搜索全部来源" },
                    "folder": { "type": "string", "description": "只在这个目录里搜索，传目录名，例如 线性代数" },
                    "ext": { "type": "string", "description": "只按文件类型过滤，例如 pdf" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "返回条数，默认 50" }
                },
                "additionalProperties": false
            }),
            kind: Kind::Library,
        },
        ToolDef {
            name: "library_preview".into(),
            description: "资料库预览。按结果 id 换取一个 HTTPS 地址，返回文件名、类型、大小和地址；不会下载到本机。地址由来源站提供，文件不经过本应用转存。".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "entryId": { "type": "string", "description": "结果 id，来自 library_search 返回的 id，例如 zyxf:123" }
                },
                "required": ["entryId"],
                "additionalProperties": false
            }),
            kind: Kind::LibraryFile { download: false },
        },
        ToolDef {
            name: "library_download".into(),
            description: "资料库下载（写操作）。把资料保存到本机可见的下载文件夹，文件名由来源站给出，不能指定路径。只对下载方式为 direct 的结果有效；下载会向来源站计数，触发限流时不会自动重试。".into(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "entryId": { "type": "string", "description": "结果 id，来自 library_search 返回的 id，例如 zyxf:123" }
                },
                "required": ["entryId"],
                "additionalProperties": false
            }),
            kind: Kind::LibraryFile { download: true },
        },
    ]
}

fn text(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn number(args: &Value, key: &str, fallback: u32) -> u32 {
    args.get(key)
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .unwrap_or(fallback)
}

fn required(args: &Value, key: &str) -> Result<String, String> {
    text(args, key).ok_or_else(|| format!("缺少参数 {key}"))
}

fn id(args: &Value, key: &str) -> Result<u64, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("缺少有效的编号参数 {key}"))
}

fn strings(args: &Value, key: &str) -> Result<Vec<String>, String> {
    match args.get(key) {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .filter(|item| !item.trim().is_empty())
                    .map(str::to_string)
                    .ok_or_else(|| format!("参数 {key} 必须是字符串列表"))
            })
            .collect(),
        _ => Err(format!("参数 {key} 必须是字符串列表")),
    }
}

fn comments(args: &Value) -> Result<BTreeMap<String, String>, String> {
    match args.get("comments") {
        None | Some(Value::Null) => Ok(BTreeMap::new()),
        Some(Value::Object(items)) => items
            .iter()
            .map(|(key, value)| {
                value
                    .as_str()
                    .map(|value| (key.clone(), value.to_string()))
                    .ok_or_else(|| "参数 comments 必须是问卷编号到评语的映射".to_string())
            })
            .collect(),
        _ => Err("参数 comments 必须是问卷编号到评语的映射".into()),
    }
}

fn small(args: &Value, key: &str) -> Result<u8, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .filter(|value| *value <= u64::from(u8::MAX))
        .map(|value| value as u8)
        .ok_or_else(|| format!("缺少有效的整数参数 {key}"))
}

/// The selected action, falling back to the action that keeps a pre-merge
/// call working (`campus_card` without `action` still returns the balance).
fn action_of(args: &Value, default: &str) -> String {
    text(args, "action").unwrap_or_else(|| default.to_string())
}

fn invalid_action(tool: &str, action: &str, allowed: &str) -> String {
    format!("{tool} 不支持 action={action}，可选 {allowed}")
}

fn timetable_request(args: &Value) -> Result<crate::timetable_custom::Request, String> {
    use crate::timetable_custom::{Action, Draft, Request, Weeks};
    let action = match required(args, "action")?.as_str() {
        "save" => Action::Save,
        "hide" => Action::Hide,
        "reset" => Action::Reset,
        other => return Err(format!("不支持的操作 {other}，只能是 save、hide 或 reset")),
    };
    let course = match args.get("course") {
        None | Some(Value::Null) => None,
        Some(value) if value.is_object() => {
            let weeks = match value.get("weeks") {
                Some(Value::String(text)) => Weeks::Text(text.clone()),
                Some(Value::Array(items)) => Weeks::List(
                    items
                        .iter()
                        .map(|item| {
                            item.as_u64()
                                .and_then(|value| u8::try_from(value).ok())
                                .ok_or_else(|| {
                                    "参数 course.weeks 必须是 1 到 60 的整数列表".to_string()
                                })
                        })
                        .collect::<Result<Vec<_>, _>>()?,
                ),
                _ => return Err("参数 course.weeks 必须是文本或整数列表".into()),
            };
            Some(Draft {
                name: required(value, "name")?,
                teacher: text(value, "teacher").unwrap_or_default(),
                location: text(value, "location").unwrap_or_default(),
                day: small(value, "day")?,
                start: small(value, "start")?,
                end: small(value, "end")?,
                weeks,
                color: match value.get("color") {
                    None | Some(Value::Null) => None,
                    Some(_) => Some(small(value, "color")?),
                },
            })
        }
        Some(_) => return Err("参数 course 必须是对象".into()),
    };
    if action == Action::Save && course.is_none() {
        return Err("save 需要 course 内容".into());
    }
    Ok(Request {
        semester: text(args, "semester").unwrap_or_default(),
        action,
        id: text(args, "id").unwrap_or_default(),
        course,
    })
}

fn query_for(name: &str, args: &Value) -> Result<school::Query, String> {
    let query = match name {
        "campus_academic" => match action_of(args, "").as_str() {
            "terms" => school::Query::Terms,
            "grades" => school::Query::Grades {
                term: text(args, "term"),
            },
            "exams" => school::Query::Exams {
                term: text(args, "term"),
            },
            "calendar" => school::Query::Calendar,
            "profile" => school::Query::Profile,
            "courses" => school::Query::Courses {
                term: text(args, "term"),
                name: required(args, "name")?,
                campus: required(args, "campus")?,
            },
            other => {
                return Err(invalid_action(
                    "campus_academic",
                    other,
                    "terms、grades、exams、calendar、profile、courses",
                ))
            }
        },
        "campus_attendance" => match action_of(args, "").as_str() {
            "streams" => school::Query::AttendanceStreams {
                start: text(args, "start"),
                end: text(args, "end"),
                page: number(args, "page", 1),
            },
            "records" => school::Query::AttendanceRecords {
                start: required(args, "start")?,
                end: required(args, "end")?,
                page: number(args, "page", 1),
            },
            other => {
                return Err(invalid_action(
                    "campus_attendance",
                    other,
                    "streams、records",
                ))
            }
        },
        "campus_card" => match action_of(args, "balance").as_str() {
            "balance" => school::Query::Card,
            "transactions" => school::Query::CardTransactions {
                start: required(args, "start")?,
                end: required(args, "end")?,
                page: number(args, "page", 1),
            },
            other => {
                return Err(invalid_action(
                    "campus_card",
                    other,
                    "balance、transactions",
                ))
            }
        },
        "campus_fitness" => match action_of(args, "overview").as_str() {
            "overview" => school::Query::Fitness,
            "score" => school::Query::FitnessScore {
                year: required(args, "year")?,
            },
            other => return Err(invalid_action("campus_fitness", other, "overview、score")),
        },
        "campus_fitness_booking" => match action_of(args, "plan").as_str() {
            "plan" => school::Query::FitnessPlan,
            "slots" => school::Query::FitnessSlots {
                date: required(args, "date")?,
                plan: required(args, "plan")?,
                location: required(args, "location")?,
            },
            "tips" => school::Query::FitnessTips {
                school: required(args, "school")?,
            },
            other => {
                return Err(invalid_action(
                    "campus_fitness_booking",
                    other,
                    "plan、slots、tips",
                ))
            }
        },
        "campus_run" => match action_of(args, "term").as_str() {
            "rules" => school::Query::RunRules,
            "terms" => school::Query::RunTerms,
            "term" => school::Query::RunTerm {
                term: text(args, "term"),
            },
            "recent" => school::Query::RunRecent,
            "detail" => school::Query::RunDetail {
                term: text(args, "term"),
            },
            other => {
                return Err(invalid_action(
                    "campus_run",
                    other,
                    "terms、term、recent、detail、rules",
                ))
            }
        },
        "campus_sports_course" => match action_of(args, "score").as_str() {
            "score" => school::Query::SportsCourse,
            "homework" => school::Query::SportsCourseHomework {
                course: required(args, "course")?,
            },
            other => {
                return Err(invalid_action(
                    "campus_sports_course",
                    other,
                    "score、homework",
                ))
            }
        },
        "campus_classroom" => match action_of(args, "").as_str() {
            "options" => school::Query::RoomOptions,
            "rooms" => school::Query::Rooms {
                campus: required(args, "campus")?,
                building: required(args, "building")?,
                date: required(args, "date")?,
                start: number(args, "start", 0) as u8,
                end: number(args, "end", 0) as u8,
            },
            other => return Err(invalid_action("campus_classroom", other, "options、rooms")),
        },
        "campus_evaluation" => match action_of(args, "list").as_str() {
            "list" => school::Query::Evaluations {
                term: text(args, "term"),
                finished: args
                    .get("finished")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            },
            other => {
                return Err(invalid_action(
                    "campus_evaluation",
                    other,
                    "list；preview 由预览流程处理",
                ))
            }
        },
        "campus_notices" => match action_of(args, "list").as_str() {
            "channels" => school::Query::NoticeChannels,
            "list" => school::Query::Notices {
                channel: required(args, "channel")?,
                limit: args
                    .get("limit")
                    .and_then(Value::as_u64)
                    .unwrap_or(20)
                    .clamp(1, 50) as u32,
            },
            other => return Err(invalid_action("campus_notices", other, "channels、list")),
        },
        "campus_faculty" => school::Query::Faculty {
            name: required(args, "name")?,
            page: args.get("page").and_then(Value::as_u64).unwrap_or(0) as u32,
        },
        "campus_leave" => match action_of(args, "window").as_str() {
            "window" => school::Query::LeaveWindow,
            "list" => school::Query::Leaves {
                page: args.get("page").and_then(Value::as_u64).unwrap_or(1) as u32,
                status: text(args, "status"),
            },
            other => return Err(invalid_action("campus_leave", other, "window、list")),
        },
        "campus_portal" => match action_of(args, "todos").as_str() {
            "todos" => school::Query::PortalTodos {
                page: args.get("page").and_then(Value::as_u64).unwrap_or(1) as u32,
            },
            "messages" => school::Query::PortalMessages {
                page: args.get("page").and_then(Value::as_u64).unwrap_or(0) as u32,
            },
            other => return Err(invalid_action("campus_portal", other, "todos、messages")),
        },
        "campus_library_booking" => match action_of(args, "my").as_str() {
            "my" => school::Query::LibraryReservations,
            "seats" => school::Query::LibraryBookingSeats {
                floor: required(args, "floor")?,
                area: required(args, "area")?,
            },
            other => return Err(invalid_action("campus_library_booking", other, "my、seats")),
        },
        "campus_gste" => school::Query::Gste,
        "campus_textbooks" => school::Query::TextbookSearch {
            keyword: required(args, "keyword")?,
            page: args.get("page").and_then(Value::as_u64).unwrap_or(1) as u32,
        },
        "campus_coupons" => match action_of(args, "list").as_str() {
            "list" => school::Query::Coupons,
            "detail" => school::Query::CouponDetail {
                card_id: required(args, "cardId")?,
            },
            other => return Err(invalid_action("campus_coupons", other, "list、detail")),
        },
        "campus_yellowpage" => school::Query::YellowPage,
        "campus_bus" => school::Query::Bus {
            date: required(args, "date")?,
        },
        "campus_lms" => match action_of(args, "").as_str() {
            "todos" => school::Query::LmsTodos,
            "overview" => school::Query::LmsOverview,
            "courses" => school::Query::LmsCourses,
            "activities" => school::Query::LmsActivities {
                course: id(args, "course")?,
            },
            "activity" => school::Query::LmsActivity {
                activity: id(args, "activity")?,
            },
            "submissions" => school::Query::LmsSubmissions {
                activity: id(args, "activity")?,
            },
            other => {
                return Err(invalid_action(
                    "campus_lms",
                    other,
                    "todos、overview、courses、activities、activity、submissions",
                ))
            }
        },
        "campus_library" => match action_of(args, "floors").as_str() {
            "floors" => school::Query::LibraryFloors,
            "areas" => school::Query::LibraryAreas {
                floor: required(args, "floor")?,
            },
            "seats" => school::Query::LibrarySeats {
                area: required(args, "area")?,
            },
            other => {
                return Err(invalid_action(
                    "campus_library",
                    other,
                    "floors、areas、seats",
                ))
            }
        },
        "campus_venues" => match action_of(args, "list").as_str() {
            "list" => school::Query::VenueList,
            "slots" => school::Query::VenueSlots {
                venue: id(args, "venue")?,
                date: required(args, "date")?,
            },
            "orders" => school::Query::VenueOrders,
            other => {
                return Err(invalid_action(
                    "campus_venues",
                    other,
                    "list、slots、orders",
                ))
            }
        },
        other => return Err(format!("未知的校园工具 {other}")),
    };
    Ok(query)
}

fn truncate(mut text: String) -> String {
    if text.chars().count() <= OUTPUT_LIMIT {
        return text;
    }
    let cut: String = text.chars().take(OUTPUT_LIMIT).collect();
    text = format!("{cut}\n…输出过长，已截断");
    text
}

fn render_mcp(value: Value) -> String {
    if let Some(items) = value.get("content").and_then(Value::as_array) {
        let texts: Vec<String> = items
            .iter()
            .filter_map(|item| item.get("text").and_then(Value::as_str))
            .map(str::to_string)
            .collect();
        if !texts.is_empty() {
            return truncate(texts.join("\n"));
        }
    }
    truncate(value.to_string())
}

impl ToolDef {
    pub async fn call(&self, app: &AppHandle, args: Value) -> Result<String, String> {
        match &self.kind {
            Kind::Campus(name) => match *name {
                "campus_timetable" => match action_of(&args, "current").as_str() {
                    "current" => {
                        let timetable = crate::run_timetable(app).await?;
                        Ok(truncate(
                            serde_json::to_string(&timetable).map_err(|_| "无法序列化课表")?,
                        ))
                    }
                    "customizations" => {
                        let data = crate::timetable_customizations(app, text(&args, "semester"))?;
                        Ok(truncate(
                            serde_json::to_string_pretty(&data)
                                .map_err(|_| "无法序列化课表修改记录")?,
                        ))
                    }
                    other => Err(invalid_action(
                        "campus_timetable",
                        other,
                        "current、customizations",
                    )),
                },
                "campus_timetable_edit" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let data =
                        crate::apply_timetable_edit(app, timetable_request(&args)?, confirm)?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data)
                            .map_err(|_| "无法序列化课表修改结果")?,
                    ))
                }
                "campus_leave_apply" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let request = school::leave::Apply {
                        leave_type: required(&args, "leaveType")?,
                        start_time: required(&args, "startTime")?,
                        end_time: required(&args, "endTime")?,
                        reason: required(&args, "reason")?,
                        destination: text(&args, "destination"),
                        contact_phone: text(&args, "contactPhone"),
                        evidence: Vec::new(),
                    };
                    crate::leave_apply_inner(app, request, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_leave_withdraw" | "campus_leave_cancel" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let id = required(&args, "id")?;
                    if *name == "campus_leave_withdraw" {
                        crate::leave_withdraw_inner(app, id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    } else {
                        crate::leave_cancel_inner(app, id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    }
                }
                "campus_library_book" | "campus_library_change" | "campus_library_action" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let seat = text(&args, "seat").unwrap_or_default();
                    let area = text(&args, "area").unwrap_or_default();
                    let reserve = text(&args, "reserveId").unwrap_or_default();
                    let kind = if *name == "campus_library_book" {
                        "book"
                    } else if *name == "campus_library_change" {
                        "change"
                    } else {
                        "action"
                    };
                    crate::library_write(app, kind, seat, area, reserve, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_venue_book" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let venue = args
                        .get("venue")
                        .and_then(Value::as_u64)
                        .ok_or_else(|| "缺少有效的场馆编号 venue".to_string())?;
                    let stocks = args
                        .get("stocks")
                        .and_then(Value::as_array)
                        .map(|items| items.iter().filter_map(Value::as_u64).collect::<Vec<_>>())
                        .unwrap_or_default();
                    let captcha = text(&args, "captcha").unwrap_or_default();
                    crate::venue_book_inner(app, venue, stocks, captcha, confirm)
                        .await
                        .map(|value| truncate(value.to_string()))
                }
                "campus_fitness_appoint" | "campus_fitness_cancel" => {
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let class_id = required(&args, "classId")?;
                    let class_time = required(&args, "classTime")?;
                    let location_id = required(&args, "locationId")?;
                    if *name == "campus_fitness_appoint" {
                        crate::fitness_appoint_inner(
                            app,
                            class_id,
                            class_time,
                            location_id,
                            confirm,
                        )
                        .await
                        .map(|value| truncate(value.to_string()))
                    } else {
                        crate::fitness_cancel_inner(app, class_id, class_time, location_id, confirm)
                            .await
                            .map(|value| truncate(value.to_string()))
                    }
                }
                "campus_evaluation" => match action_of(&args, "list").as_str() {
                    "preview" => {
                        let request = school::evaluation::Prepare {
                            ids: strings(&args, "ids")?,
                            rank: args
                                .get("rank")
                                .and_then(Value::as_u64)
                                .unwrap_or(2)
                                .clamp(1, 5) as u8,
                            comment: text(&args, "comment").unwrap_or_default(),
                            overrides: BTreeMap::new(),
                            comments: comments(&args)?,
                        };
                        let data = crate::prepare_evaluations(app, request).await?;
                        Ok(truncate(
                            serde_json::to_string_pretty(&data)
                                .map_err(|_| "无法序列化评教预览")?,
                        ))
                    }
                    "list" => {
                        let query = query_for(name, &args)?;
                        let data = crate::run_school_query(app, query, None, true).await?;
                        Ok(truncate(
                            serde_json::to_string(&data).map_err(|_| "无法序列化查询结果")?,
                        ))
                    }
                    other => Err(invalid_action("campus_evaluation", other, "list、preview")),
                },
                "campus_evaluations_submit" => {
                    let preview_id = required(&args, "previewId")?;
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    if !confirm {
                        return Ok(truncate(
                            serde_json::json!({
                                "confirmRequired": true,
                                "previewId": preview_id,
                                "message": "尚未提交。请把预览中的课程、评分和评语如实告知用户；用户明确要求提交后，再带 confirm=true 调用。",
                            })
                            .to_string(),
                        ));
                    }
                    let data = crate::submit_evaluations(app, preview_id).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化评教结果")?,
                    ))
                }
                "campus_lms_drive" => {
                    let state = app.state::<crate::AppState>();
                    let action = action_of(&args, "list");
                    let result = match action.as_str() {
                        "list" => {
                            let query = crate::features::lms_drive::DriveListQuery {
                                parent_id: args.get("parentId").and_then(Value::as_u64),
                                keyword: text(&args, "keyword"),
                                kind: text(&args, "kind"),
                                page: args
                                    .get("page")
                                    .and_then(Value::as_u64)
                                    .map(|value| value as u32),
                                page_size: args
                                    .get("pageSize")
                                    .and_then(Value::as_u64)
                                    .map(|value| value as u32),
                                sort: text(&args, "sort"),
                                reverse: args.get("reverse").and_then(Value::as_bool),
                            };
                            let page =
                                crate::features::lms_drive::list_inner(app, &state, query).await?;
                            serde_json::to_value(page)
                                .map_err(|_| "无法序列化网盘列表".to_string())?
                        }
                        "storage" => crate::features::lms_drive::storage_inner(app, &state).await?,
                        "limits" => crate::features::lms_drive::limits_inner(app, &state).await?,
                        "references" => {
                            let upload = id(&args, "uploadId")?;
                            crate::features::lms_drive::references_inner(app, &state, upload)
                                .await?
                        }
                        "webdav" => serde_json::to_value(
                            crate::features::lms_drive_webdav::status_snapshot(),
                        )
                        .map_err(|_| "无法序列化 WebDAV 状态".to_string())?,
                        other => {
                            return Err(invalid_action(
                                "campus_lms_drive",
                                other,
                                "list、storage、limits、references、webdav",
                            ))
                        }
                    };
                    Ok(truncate(
                        json!({ "action": action, "result": result }).to_string(),
                    ))
                }
                "campus_lms_drive_download" => {
                    let state = app.state::<crate::AppState>();
                    let upload = id(&args, "uploadId")?;
                    let name = required(&args, "name")?;
                    let chunked = args
                        .get("chunked")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let parent = args.get("parentId").and_then(Value::as_u64);
                    let data = crate::features::lms_drive::download_inner(
                        app, &state, upload, &name, chunked, parent,
                    )
                    .await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化下载结果")?,
                    ))
                }
                "campus_lms_drive_edit" => {
                    let state = app.state::<crate::AppState>();
                    let action = required(&args, "action")?;
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let parent = args.get("parentId").and_then(Value::as_u64);
                    let chunked = args
                        .get("chunked")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    match action.as_str() {
                        "upload" => {
                            let path = required(&args, "path")?;
                            let info = crate::features::lms_drive::probe_inner(app, &path)?;
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "upload",
                                        "parentId": parent.unwrap_or(0),
                                        "file": serde_json::to_value(info)
                                            .map_err(|_| "无法序列化文件信息")?,
                                        "message": "尚未上传。请把文件名、大小和是否分片告知用户；用户明确要求上传后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::upload_inner(
                                app, &state, parent, &path,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化上传结果")?,
                            ))
                        }
                        "mkdir" => {
                            let name = required(&args, "name")?;
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "mkdir",
                                        "parentId": parent.unwrap_or(0),
                                        "name": name,
                                        "message": "尚未新建。请向用户复述文件夹名称；用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::create_folder_inner(
                                app, &state, parent, &name,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化新建结果")?,
                            ))
                        }
                        "rename" => {
                            let upload = id(&args, "uploadId")?;
                            let name = required(&args, "name")?;
                            if chunked {
                                return Err("分片文件暂不支持重命名，请下载后重新上传".into());
                            }
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "rename",
                                        "uploadId": upload,
                                        "name": name,
                                        "message": "尚未重命名。请向用户复述旧名称与新名称；用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::rename_inner(
                                app, &state, upload, &name, false,
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化重命名结果")?,
                            ))
                        }
                        "delete" => {
                            let upload = id(&args, "uploadId")?;
                            let name = text(&args, "name");
                            if !confirm {
                                return Ok(truncate(
                                    json!({
                                        "confirmRequired": true,
                                        "action": "delete",
                                        "uploadId": upload,
                                        "name": name,
                                        "chunked": chunked,
                                        "parentId": parent.unwrap_or(0),
                                        "message": "尚未删除。请向用户复述要删除的文件；分片文件会整组删除。用户明确要求后再带 confirm=true 调用。"
                                    })
                                    .to_string(),
                                ));
                            }
                            let data = crate::features::lms_drive::delete_inner(
                                app,
                                &state,
                                upload,
                                chunked,
                                parent,
                                name.as_deref(),
                            )
                            .await?;
                            Ok(truncate(
                                serde_json::to_string_pretty(&data)
                                    .map_err(|_| "无法序列化删除结果")?,
                            ))
                        }
                        other => Err(invalid_action(
                            "campus_lms_drive_edit",
                            other,
                            "upload、mkdir、rename、delete",
                        )),
                    }
                }
                "campus_lms_download" => {
                    let upload = id(&args, "upload")?;
                    let name = required(&args, "name")?;
                    let data = crate::download_lms_file(app, upload, name).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化下载结果")?,
                    ))
                }
                "workbench_files" => {
                    let request: crate::WorkbenchRead = serde_json::from_value(args)
                        .map_err(|error| format!("参数格式不正确：{error}"))?;
                    let data = crate::run_workbench_read(app, request).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化工作台内容")?,
                    ))
                }
                "workbench_edit" => {
                    let request: crate::WorkbenchEdit = serde_json::from_value(args)
                        .map_err(|error| format!("参数格式不正确：{error}"))?;
                    let data = crate::run_workbench_edit(app, request).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data)
                            .map_err(|_| "无法序列化工作台修改结果")?,
                    ))
                }
                "campus_lms_submit" => {
                    let request = school::lms::Homework {
                        activity: id(&args, "activity")?,
                        comment: text(&args, "comment").unwrap_or_default(),
                        files: strings(&args, "files")?,
                        draft: args.get("draft").and_then(Value::as_bool).unwrap_or(false),
                    };
                    let confirm = args
                        .get("confirm")
                        .and_then(Value::as_bool)
                        .unwrap_or(false);
                    let data = crate::run_lms_homework(app, request, confirm).await?;
                    Ok(truncate(
                        serde_json::to_string_pretty(&data).map_err(|_| "无法序列化提交结果")?,
                    ))
                }
                other => {
                    let query = query_for(other, &args)?;
                    let data = crate::run_school_query(app, query, None, true).await?;
                    Ok(truncate(
                        serde_json::to_string(&data).map_err(|_| "无法序列化查询结果")?,
                    ))
                }
            },
            Kind::Library => {
                let query = text(&args, "query").unwrap_or_default();
                let source = text(&args, "source");
                let folder = text(&args, "folder");
                let ext = text(&args, "ext");
                let limit = number(&args, "limit", 50) as usize;
                crate::features::library::search_for_tool(
                    app,
                    &query,
                    source.as_deref(),
                    folder.as_deref(),
                    ext.as_deref(),
                    limit,
                )
            }
            Kind::LibraryFile { download } => {
                let entry_id = required(&args, "entryId")?;
                if *download {
                    crate::features::library::download_for_tool(app, &entry_id).await
                } else {
                    crate::features::library::link_for_tool(&entry_id).await
                }
            }
            Kind::Mcp { server, tool } => {
                let mut session = mcp::Session::connect(server).await?;
                let result = session.call_tool(tool, args).await?;
                Ok(render_mcp(result))
            }
        }
    }
}

/// Translate a saved MCP call before dispatch. The stored arguments are kept
/// and the merged action is added, so old clients do not need to change.
pub fn legacy(name: &str, args: &Value) -> Option<(&'static str, Value)> {
    let (tool, action) = crate::tool_names::merged(name)?;
    let mut args = args.clone();
    if let Some(action) = action {
        if let Some(map) = args.as_object_mut() {
            map.insert("action".into(), json!(action));
        }
    }
    Some((tool, args))
}

/// Built-in tools plus the tools of every enabled MCP server.
pub async fn build(app: &AppHandle) -> Vec<ToolDef> {
    let mut defs = builtin();
    let path = match crate::mcp_path(app) {
        Ok(path) => path,
        Err(_) => return defs,
    };
    let book = match mcp::load(&path) {
        Ok(book) => book,
        Err(_) => return defs,
    };
    for server in book.servers.iter().filter(|server| server.enabled) {
        let Ok(tools) = mcp::probe(server).await else {
            // A broken server must not stop the conversation.
            continue;
        };
        for tool in tools {
            let name = mcp_tool_name(&server.id, &tool.name);
            defs.push(ToolDef {
                name,
                description: if tool.description.is_empty() {
                    format!("{} 提供的工具", server.name)
                } else {
                    tool.description
                },
                parameters: tool.input_schema,
                kind: Kind::Mcp {
                    server: server.clone(),
                    tool: tool.name,
                },
            });
        }
    }
    defs
}

fn mcp_tool_name(server: &str, tool: &str) -> String {
    let sanitize = |value: &str| -> String {
        value
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    };
    format!("mcp__{}__{}", sanitize(server), sanitize(tool))
}

pub fn info(defs: &[ToolDef]) -> Vec<ToolInfo> {
    defs.iter()
        .map(|def| ToolInfo {
            name: def.name.clone(),
            description: def.description.clone(),
            source: match def.kind {
                Kind::Campus(_) => "campus".into(),
                Kind::Library | Kind::LibraryFile { .. } => "library".into(),
                Kind::Mcp { .. } => "mcp".into(),
            },
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluation_comments_are_typed() {
        let parsed = comments(&json!({"comments": {"q": "老师认真负责"}})).unwrap();
        assert_eq!(parsed.get("q").map(String::as_str), Some("老师认真负责"));
        assert!(comments(&json!({})).unwrap().is_empty());
        assert!(comments(&json!({"comments": {"q": 1}})).is_err());
        assert!(comments(&json!({"comments": []})).is_err());
    }

    #[test]
    fn timetable_edits_are_typed() {
        let request = timetable_request(&json!({
            "action": "save",
            "course": {
                "name": "自习",
                "day": 3,
                "start": 3,
                "end": 4,
                "weeks": "1-4,6"
            }
        }))
        .unwrap();
        let course = request.course.unwrap();
        assert_eq!(course.name, "自习");
        assert!(
            matches!(&course.weeks, crate::timetable_custom::Weeks::Text(text) if text == "1-4,6")
        );
        assert!(request.id.is_empty());

        let listed = timetable_request(&json!({
            "action": "save",
            "course": {"name": "自习", "day": 3, "start": 3, "end": 4, "weeks": [1, 2]}
        }))
        .unwrap();
        assert!(
            matches!(&listed.course.unwrap().weeks, crate::timetable_custom::Weeks::List(weeks) if weeks == &vec![1, 2])
        );

        assert!(timetable_request(&json!({"action": "delete"})).is_err());
        assert!(timetable_request(&json!({"action": "save"})).is_err());
        assert!(timetable_request(&json!({"action": "hide"})).is_ok());
        assert!(timetable_request(
            &json!({"action": "save", "course": {"name": "x", "day": 1, "start": 1, "end": 2}})
        )
        .is_err());
    }

    #[test]
    fn maps_actions_to_queries() {
        assert!(matches!(
            query_for(
                "campus_academic",
                &json!({"action": "grades", "term": "2025-2026-1"})
            )
            .unwrap(),
            school::Query::Grades { .. }
        ));
        assert!(matches!(
            query_for("campus_academic", &json!({"action": "profile"})).unwrap(),
            school::Query::Profile
        ));
        assert!(matches!(
            query_for("campus_card", &json!({})).unwrap(),
            school::Query::Card
        ));
        assert!(matches!(
            query_for(
                "campus_card",
                &json!({"action": "transactions", "start": "2026-01-01", "end": "2026-01-31"})
            )
            .unwrap(),
            school::Query::CardTransactions { .. }
        ));
        assert!(query_for("campus_attendance", &json!({"action": "records"})).is_err());
        assert!(query_for("campus_attendance", &json!({"action": "streams"})).is_ok());
        assert!(query_for("nope", &json!({})).is_err());
        assert!(matches!(
            query_for("campus_lms", &json!({"action": "activities", "course": 12})).unwrap(),
            school::Query::LmsActivities { course: 12 }
        ));
        assert!(query_for("campus_lms", &json!({"action": "activities", "course": 0})).is_err());
        assert!(matches!(
            query_for("campus_lms", &json!({"action": "overview"})).unwrap(),
            school::Query::LmsOverview
        ));
        assert!(matches!(
            query_for("campus_library", &json!({"action": "seats", "area": "A"})).unwrap(),
            school::Query::LibrarySeats { .. }
        ));
        assert!(matches!(
            query_for("campus_evaluation", &json!({"finished": true})).unwrap(),
            school::Query::Evaluations { finished: true, .. }
        ));
        assert!(matches!(
            query_for("campus_venues", &json!({})).unwrap(),
            school::Query::VenueList
        ));
        assert!(matches!(
            query_for("campus_notices", &json!({"channel": "dean"})).unwrap(),
            school::Query::Notices { .. }
        ));
    }

    #[test]
    fn merged_tools_cover_every_query_and_stay_small() {
        let defs = builtin();
        let names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "campus_timetable",
                "campus_timetable_edit",
                "campus_academic",
                "campus_attendance",
                "campus_card",
                "campus_fitness",
                "campus_fitness_booking",
                "campus_venue_book",
                "campus_fitness_appoint",
                "campus_fitness_cancel",
                "campus_run",
                "campus_sports_course",
                "campus_classroom",
                "campus_evaluation",
                "campus_evaluations_submit",
                "campus_notices",
                "campus_faculty",
                "campus_textbooks",
                "campus_coupons",
                "campus_leave",
                "campus_leave_apply",
                "campus_leave_withdraw",
                "campus_leave_cancel",
                "campus_portal",
                "campus_library_booking",
                "campus_library_book",
                "campus_library_change",
                "campus_library_action",
                "campus_gste",
                "campus_yellowpage",
                "campus_bus",
                "campus_lms",
                "campus_lms_download",
                "campus_lms_submit",
                "campus_lms_drive",
                "campus_lms_drive_download",
                "campus_lms_drive_edit",
                "campus_library",
                "campus_venues",
                "workbench_files",
                "workbench_edit",
                "library_search",
                "library_preview",
                "library_download",
            ]
        );
        for def in &defs {
            assert_eq!(def.parameters["type"], "object");
        }
    }

    #[test]
    fn legacy_names_are_translated_to_merged_actions() {
        let (tool, args) = legacy("campus_grades", &json!({"term": "2025-2026-1"})).unwrap();
        assert_eq!(tool, "campus_academic");
        assert_eq!(args["action"], "grades");
        assert_eq!(args["term"], "2025-2026-1");

        let (tool, args) = legacy("campus_evaluations_preview", &json!({"ids": ["q"]})).unwrap();
        assert_eq!(tool, "campus_evaluation");
        assert_eq!(args["action"], "preview");

        assert!(legacy("campus_card", &json!({})).is_none());
        assert!(legacy("campus_grades", &json!({})).is_some());
        assert_eq!(
            crate::tool_names::canonical_name("campus_card_transactions"),
            "campus_card"
        );
        assert_eq!(
            crate::tool_names::canonical_name("campus_card"),
            "campus_card"
        );
    }

    #[test]
    fn sanitizes_mcp_tool_names() {
        assert_eq!(
            mcp_tool_name("cn.xjtu.campus", "read file"),
            "mcp__cn_xjtu_campus__read_file"
        );
    }

    #[test]
    fn truncates_long_output() {
        let long = "x".repeat(OUTPUT_LIMIT + 10);
        let cut = truncate(long);
        assert!(cut.contains("已截断"));
    }

    #[test]
    fn builtin_tools_are_unique() {
        let defs = builtin();
        let mut names: Vec<&str> = defs.iter().map(|def| def.name.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), defs.len());
        assert!(defs.iter().all(|def| def.parameters["type"] == "object"));
    }

    #[test]
    fn renders_mcp_text_content() {
        let rendered = render_mcp(json!({"content": [{"type": "text", "text": "hello"}]}));
        assert_eq!(rendered, "hello");
    }
}
