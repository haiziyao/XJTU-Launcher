//! Campus business adapters. Protocol research: dev-docs/CAMPUS_FEATURES.md.
//! This module never submits passwords or sends evaluation answers during a query.
pub mod attendance;
pub mod card;
pub mod coupon;
pub mod direct;
pub mod evaluation;
pub mod graduate;
pub mod gste;
pub mod inbox;
pub mod jwapp;
pub mod leave;
pub mod library;
pub mod library_booking;
pub mod lms;
pub mod notices;
#[allow(dead_code)]
pub mod portal;
pub mod profile;
pub mod public;
pub mod queries;
#[allow(dead_code)]
pub mod sports;
pub mod textbook;
pub mod transport;
pub mod venue;

/// SSO entry used when a direct session is created; the card service is the
/// most common reason to need one.
pub use attendance::label_courses;
pub use card::LOGIN_URL as CARD_LOGIN;
pub use library::LOGIN_URL as LIBRARY_LOGIN;
pub use lms::LOGIN_URL as LMS_LOGIN;
pub use queries::{Query, query};
use serde::Serialize;
pub use sports::LOGIN as FITNESS_LOGIN;
pub use venue::HOME_URL as VENUE_HOME;
pub use venue::LOGIN_URL as VENUE_LOGIN;
pub use venue::index_logged_in as venue_index_logged_in;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Feature {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub backend: &'static str,
    pub reference: &'static str,
}

/// Whether the saved account can still open the academic system. Only the
/// undergraduate adapter has a lightweight session probe today.
pub async fn academic_available(account: &crate::launcher::accounts::Account) -> bool {
    account.degree != "undergraduate" || transport::Client::connect(account.clone()).await.is_ok()
}

/// Backend availability is separate from UI completion and real-account verification.
pub fn catalog() -> Vec<Feature> {
    [
        (
            "grades",
            "成绩查询",
            "学习与教务",
            "undergraduate/postgraduate",
            "jwxt/score.py; gmis/score.py",
        ),
        (
            "evaluations",
            "一键评教",
            "学习与教务",
            "undergraduate",
            "jwxt/judge.py; gste/judge.py",
        ),
        (
            "exams",
            "考试安排",
            "学习与教务",
            "undergraduate",
            "jwxt/schedule.py",
        ),
        (
            "rooms",
            "空闲教室",
            "学习与教务",
            "undergraduate",
            "jwxt/empty_room.py",
        ),
        (
            "courses",
            "全校课程",
            "学习与教务",
            "undergraduate",
            "jwxt/school_course.py",
        ),
        (
            "calendar",
            "校历",
            "学习与教务",
            "public",
            "jwxt/calendar.py",
        ),
        (
            "attendance",
            "考勤查询",
            "学习与教务",
            "undergraduate",
            "attendance/attendance.py",
        ),
        (
            "lms",
            "思源学堂",
            "学习与教务",
            "undergraduate",
            "lms/lms.py",
        ),
        (
            "notices",
            "通知订阅",
            "校园生活",
            "public",
            "app/threads/NoticeThread.py",
        ),
        (
            "card",
            "校园卡",
            "校园生活",
            "undergraduate",
            "card/campus_card.py",
        ),
        (
            "library",
            "图书馆座位",
            "校园生活",
            "undergraduate",
            "library/seats.py",
        ),
        (
            "fitness",
            "体测成绩",
            "校园生活",
            "undergraduate",
            "fitness/score.py",
        ),
        (
            "venues",
            "场馆预约",
            "校园生活",
            "undergraduate",
            "app/sessions/venue_session.py; app/venues/venue.py",
        ),
        (
            "profile",
            "学籍档案",
            "校园生活",
            "undergraduate",
            "app/sessions/hello_session.py; hello/profile.py",
        ),
    ]
    .into_iter()
    .map(|(id, name, category, backend, reference)| Feature {
        id,
        name,
        category,
        backend,
        reference,
    })
    .collect()
}
