use super::{Kind, ToolDef};
use serde_json::{json, Value};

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
