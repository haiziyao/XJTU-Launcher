use super::args::*;
use super::execute::*;
use super::*;
use crate::school;
use serde_json::json;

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
    assert!(matches!(&course.weeks, crate::timetable_custom::Weeks::Text(text) if text == "1-4,6"));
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
