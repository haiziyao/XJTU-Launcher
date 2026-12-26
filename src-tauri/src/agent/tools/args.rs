use crate::school;
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn text(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

pub(super) fn number(args: &Value, key: &str, fallback: u32) -> u32 {
    args.get(key)
        .and_then(Value::as_u64)
        .map(|value| value as u32)
        .unwrap_or(fallback)
}

pub(super) fn required(args: &Value, key: &str) -> Result<String, String> {
    text(args, key).ok_or_else(|| format!("缺少参数 {key}"))
}

pub(super) fn id(args: &Value, key: &str) -> Result<u64, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .filter(|value| *value > 0)
        .ok_or_else(|| format!("缺少有效的编号参数 {key}"))
}

pub(super) fn strings(args: &Value, key: &str) -> Result<Vec<String>, String> {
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

pub(super) fn comments(args: &Value) -> Result<BTreeMap<String, String>, String> {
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

pub(super) fn small(args: &Value, key: &str) -> Result<u8, String> {
    args.get(key)
        .and_then(Value::as_u64)
        .filter(|value| *value <= u64::from(u8::MAX))
        .map(|value| value as u8)
        .ok_or_else(|| format!("缺少有效的整数参数 {key}"))
}

/// The selected action, falling back to the action that keeps a pre-merge
/// call working (`campus_card` without `action` still returns the balance).
pub(super) fn action_of(args: &Value, default: &str) -> String {
    text(args, "action").unwrap_or_else(|| default.to_string())
}

pub(super) fn invalid_action(tool: &str, action: &str, allowed: &str) -> String {
    format!("{tool} 不支持 action={action}，可选 {allowed}")
}

pub(super) fn timetable_request(args: &Value) -> Result<crate::timetable_custom::Request, String> {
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

pub(super) fn query_for(name: &str, args: &Value) -> Result<school::Query, String> {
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
