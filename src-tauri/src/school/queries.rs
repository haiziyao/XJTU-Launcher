use super::transport::{condition, field, AcademicRead, Client, CAMPUS_CODES};
use crate::{
    accounts::Account,
    network::{self, AccessMode, Transport},
};
use scraper::{Html, Selector};
use serde::Deserialize;
use serde_json::{json, Value};
use url::Url;

#[derive(Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Query {
    Grades {
        term: Option<String>,
    },
    Exams {
        term: Option<String>,
    },
    Terms,
    Evaluations {
        term: Option<String>,
        finished: bool,
    },
    RoomOptions,
    Rooms {
        campus: String,
        building: String,
        date: String,
        start: u8,
        end: u8,
    },
    Courses {
        term: Option<String>,
        name: String,
        campus: String,
    },
    Calendar,
    AttendanceStreams {
        start: Option<String>,
        end: Option<String>,
        page: u32,
    },
    AttendanceRecords {
        start: String,
        end: String,
        page: u32,
    },
    Card,
    CardTransactions {
        start: String,
        end: String,
        page: u32,
    },
    Fitness,
    FitnessScore {
        year: String,
    },
    FitnessPlan,
    FitnessSlots {
        date: String,
        plan: String,
        location: String,
    },
    FitnessTips {
        school: String,
    },
    RunRules,
    RunTerms,
    RunTerm {
        term: Option<String>,
    },
    RunRecent,
    RunDetail {
        term: Option<String>,
    },
    SportsCourse,
    SportsCourseHomework {
        course: String,
    },
    /// Raw measurement and history for one fitness item (1–7).
    FitnessItem {
        item: u8,
        year: String,
    },
    Profile,
    LmsCourses,
    LmsActivities {
        course: u64,
    },
    LmsActivity {
        activity: u64,
    },
    LmsSubmissions {
        activity: u64,
    },
    LmsOverview,
    LmsTodos,
    NoticeChannels,
    Notices {
        channel: String,
        limit: u32,
    },
    /// Body, title and attachment links of one notice article.
    NoticeDetail {
        url: String,
    },
    LibraryFloors,
    LibraryAreas {
        floor: String,
    },
    LibrarySeats {
        area: String,
    },
    LibraryReservations,
    LibraryBookingSeats {
        floor: String,
        area: String,
    },
    VenueList,
    VenueSlots {
        venue: u64,
        date: String,
    },
    VenueOrders,
    /// 教师信息；`page` is zero-based.
    Faculty {
        name: String,
        page: u32,
    },
    YellowPage,
    Bus {
        date: String,
    },
    LeaveWindow,
    LeaveFlowPreview {
        leave_type: String,
    },
    Leaves {
        page: u32,
        status: Option<String>,
    },
    PortalTodos {
        page: u32,
    },
    PortalMessages {
        page: u32,
    },
    TextbookSearch {
        keyword: String,
        page: u32,
    },
    Coupons,
    CouponDetail {
        #[serde(rename = "cardId")]
        card_id: String,
    },
    Gste,
}
impl Query {
    pub fn feature(&self) -> &'static str {
        match self {
            Self::Grades { .. } => "grades",
            Self::Exams { .. } => "exams",
            Self::Terms | Self::Courses { .. } => "courses",
            Self::Evaluations { .. } => "evaluations",
            Self::RoomOptions | Self::Rooms { .. } => "rooms",
            Self::Calendar => "calendar",
            Self::AttendanceStreams { .. } | Self::AttendanceRecords { .. } => "attendance",
            Self::Card | Self::CardTransactions { .. } => "card",
            Self::Fitness
            | Self::FitnessScore { .. }
            | Self::FitnessItem { .. }
            | Self::FitnessPlan
            | Self::FitnessSlots { .. }
            | Self::FitnessTips { .. }
            | Self::RunRules
            | Self::RunTerms
            | Self::RunTerm { .. }
            | Self::RunRecent
            | Self::RunDetail { .. }
            | Self::SportsCourse
            | Self::SportsCourseHomework { .. } => "fitness",
            Self::Profile => "profile",
            Self::LmsCourses
            | Self::LmsActivities { .. }
            | Self::LmsActivity { .. }
            | Self::LmsSubmissions { .. }
            | Self::LmsOverview
            | Self::LmsTodos => "lms",
            Self::NoticeChannels | Self::Notices { .. } | Self::NoticeDetail { .. } => "notices",
            Self::LibraryFloors
            | Self::LibraryAreas { .. }
            | Self::LibrarySeats { .. }
            | Self::LibraryReservations
            | Self::LibraryBookingSeats { .. } => "library",
            Self::VenueList | Self::VenueSlots { .. } | Self::VenueOrders => "venues",
            Self::Faculty { .. } | Self::YellowPage => "notices",
            Self::Bus { .. } => "venues",
            Self::LeaveWindow | Self::LeaveFlowPreview { .. } | Self::Leaves { .. } => "leave",
            Self::PortalTodos { .. } | Self::PortalMessages { .. } => "inbox",
            Self::TextbookSearch { .. } => "textbook",
            Self::Coupons | Self::CouponDetail { .. } => "coupons",
            Self::Gste => "evaluations",
        }
    }
    /// How long a stored answer may be served without asking the school again.
    /// Live-state pages (seats, slots, card) stay short; catalog-like pages can
    /// stay for a day. Evaluations are omitted because their write flow needs
    /// the current state on every open.
    pub fn cache_ttl(&self) -> Option<u64> {
        Some(match self {
            Self::Grades { .. } | Self::Exams { .. } => 600,
            Self::Terms => 86_400,
            Self::Evaluations { .. } => return None,
            Self::RoomOptions => 86_400,
            Self::Rooms { .. } => 300,
            Self::Courses { .. } => 1_800,
            Self::Calendar => 86_400,
            Self::AttendanceStreams { .. } => 86_400,
            Self::AttendanceRecords { .. } => 600,
            Self::Card | Self::CardTransactions { .. } => 180,
            Self::Fitness | Self::FitnessScore { .. } | Self::FitnessItem { .. } => 86_400,
            Self::Profile => 3_600,
            Self::LmsCourses => 600,
            Self::LmsActivities { .. } | Self::LmsActivity { .. } => 300,
            Self::LmsSubmissions { .. } => 120,
            Self::LmsOverview => 300,
            // 待办 is the page that must follow a fresh submission; keep it
            // short even though the materials scan can stay cached.
            Self::LmsTodos => 60,
            Self::NoticeChannels => 86_400,
            Self::Notices { .. } => 300,
            Self::NoticeDetail { .. } => 86_400,
            Self::LibraryFloors => 86_400,
            Self::LibraryAreas { .. } => 21_600,
            Self::LibrarySeats { .. } => 30,
            Self::LibraryReservations => 15,
            Self::LibraryBookingSeats { .. } => 30,
            Self::VenueList => 43_200,
            Self::VenueSlots { .. } => 60,
            Self::VenueOrders => 120,
            Self::Faculty { .. } => 3_600,
            Self::YellowPage => 86_400,
            Self::Bus { .. } => 300,
            Self::FitnessPlan => 600,
            Self::FitnessSlots { .. } => 60,
            Self::FitnessTips { .. } => 86_400,
            Self::RunRules
            | Self::RunTerms
            | Self::RunTerm { .. }
            | Self::RunRecent
            | Self::RunDetail { .. } => 300,
            Self::SportsCourse | Self::SportsCourseHomework { .. } => 600,
            Self::LeaveWindow | Self::LeaveFlowPreview { .. } => 3_600,
            Self::Leaves { .. } => 60,
            Self::PortalTodos { .. } => 30,
            Self::PortalMessages { .. } => 60,
            Self::TextbookSearch { .. } => 3_600,
            Self::Coupons | Self::CouponDetail { .. } => 120,
            Self::Gste => return None,
        })
    }
    pub fn validate(&self) -> Result<(), String> {
        match self {
            Self::Grades { term }
            | Self::Exams { term }
            | Self::Evaluations { term, .. }
            | Self::Courses { term, .. } => {
                if let Some(term) = term {
                    validate_term(term)?;
                }
            }
            Self::Rooms {
                campus,
                building,
                date,
                start,
                end,
            } if campus.len() > 128
                || building.len() > 128
                || !valid_date(date)
                || *start == 0
                || end < start
                || *end > 14 =>
            {
                return Err("请选择有效校区、日期和节次范围".into());
            }
            Self::AttendanceStreams { start, end, page }
                if !(1..=500).contains(page)
                    || start.as_deref().is_some_and(|date| !valid_date(date))
                    || end.as_deref().is_some_and(|date| !valid_date(date))
                    || matches!((start, end), (Some(start), Some(end)) if start > end) =>
            {
                return Err("请选择有效的日期范围和页码".into());
            }
            Self::AttendanceRecords { start, end, page }
                if !(1..=500).contains(page)
                    || !valid_date(start)
                    || !valid_date(end)
                    || start > end =>
            {
                return Err("请选择有效的日期范围和页码".into());
            }
            Self::CardTransactions { start, end, page }
                if !(1..=200).contains(page)
                    || !valid_date(start)
                    || !valid_date(end)
                    || start > end =>
            {
                return Err("请选择有效的日期范围和页码".into());
            }
            Self::FitnessScore { year } | Self::FitnessItem { year, .. }
                if year.len() != 4 || !year.bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                return Err("请选择有效的体测学年".into());
            }
            Self::FitnessItem { item, .. } if !(1..=7).contains(item) => {
                return Err("请选择有效的体测项目".into());
            }
            Self::LmsActivities { course } if !(1..=9_999_999).contains(course) => {
                return Err("课程编号无效".into());
            }
            Self::LmsActivity { activity } | Self::LmsSubmissions { activity }
                if !(1..=9_999_999_999).contains(activity) =>
            {
                return Err("活动编号无效".into());
            }
            Self::Notices { channel, limit } => super::notices::validate(channel, *limit)?,
            Self::NoticeDetail { url } => super::notices::validate_detail(url)?,
            Self::LibraryAreas { floor } if !super::library::valid_floor(floor) => {
                return Err("请选择有效的图书馆楼层".into());
            }
            Self::LibrarySeats { area } if !super::library::valid_area(area) => {
                return Err("请选择有效的图书馆区域".into());
            }
            Self::LibraryBookingSeats { floor, area }
                if !super::library::valid_floor(floor) || !super::library::valid_area(area) =>
            {
                return Err("请选择有效的图书馆楼层和区域".into());
            }
            Self::VenueSlots { venue, date }
                if !(1..=9_999_999).contains(venue) || !valid_date(date) =>
            {
                return Err("请选择有效的场馆和日期".into());
            }
            Self::Faculty { name, page } if name.chars().count() > 64 || *page > 200 => {
                return Err("请填写有效的教师姓名".into());
            }
            Self::Bus { date } if !valid_date(date) => {
                return Err("请选择有效的乘车日期".into());
            }
            Self::FitnessSlots {
                date,
                plan,
                location,
            } if !valid_date(date)
                || plan.is_empty()
                || location.is_empty()
                || plan.len() > 64
                || location.len() > 64 =>
            {
                return Err("请选择有效的体测日期与场次".into());
            }
            Self::FitnessTips { school } if school.is_empty() || school.len() > 64 => {
                return Err("体测预约说明参数无效".into());
            }
            Self::SportsCourseHomework { course } if course.is_empty() || course.len() > 64 => {
                return Err("体育课编号无效".into());
            }
            Self::LeaveFlowPreview { leave_type }
                if !matches!(leave_type.as_str(), "SICK" | "PERSONAL") =>
            {
                return Err("请选择病假或事假".into());
            }
            Self::Leaves { page, status }
                if !(1..=200).contains(page)
                    || status.as_deref().is_some_and(|value| value.len() > 32) =>
            {
                return Err("请假列表参数无效".into());
            }
            Self::PortalTodos { page } if !(1..=100).contains(page) => {
                return Err("待办页码无效".into());
            }
            Self::PortalMessages { page } if *page > 100 => {
                return Err("消息页码无效".into());
            }
            Self::TextbookSearch { keyword, page } => {
                super::textbook::validate(keyword, *page)?;
            }
            Self::CouponDetail { card_id } => super::coupon::validate_card_id(card_id)?,
            _ => {}
        }
        if let Self::Courses { name, campus, .. } = self {
            if name.len() > 256 || campus.len() > 128 {
                return Err("课程查询条件过长".into());
            }
        }
        Ok(())
    }
}
fn validate_term(term: &str) -> Result<(), String> {
    let parts: Vec<_> = term.split('-').collect();
    if parts.len() != 3
        || parts[0].len() != 4
        || parts[1].len() != 4
        || !parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return Err("学期格式应为 2026-2027-1".into());
    }
    let year: u32 = parts[0].parse().map_err(|_| "学期格式无效")?;
    if parts[1].parse::<u32>().ok() != Some(year + 1) || !matches!(parts[2], "1" | "2" | "3" | "4")
    {
        return Err("学期年份或编号无效".into());
    }
    Ok(())
}
pub(super) fn valid_date(value: &str) -> bool {
    let p: Vec<_> = value.split('-').collect();
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return false;
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        p[0].parse::<u32>(),
        p[1].parse::<u32>(),
        p[2].parse::<u32>(),
    ) else {
        return false;
    };
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if y % 400 == 0 || y % 4 == 0 && y % 100 != 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    };
    (2000..=2200).contains(&y) && d > 0 && d <= max
}
pub async fn query(
    account: Option<Account>,
    query: Query,
) -> Result<(Value, Option<String>), String> {
    query_with_core(account, query, None).await
}

pub(crate) async fn query_with_core(
    account: Option<Account>,
    query: Query,
    core: Option<crate::context::CoreSession>,
) -> Result<(Value, Option<String>), String> {
    query.validate()?;
    if matches!(query, Query::Calendar) {
        return calendar().await.map(|v| (v, None));
    }
    if matches!(query, Query::LibraryFloors) {
        return Ok((super::library::floors(), None));
    }
    if matches!(
        query,
        Query::Faculty { .. } | Query::YellowPage | Query::Bus { .. }
    ) {
        let value = match query {
            Query::Faculty { name, page } => super::public::faculty(&name, page).await?,
            Query::YellowPage => super::public::yellowpage().await?,
            Query::Bus { date } => super::public::bus(&date).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::NoticeChannels | Query::Notices { .. } | Query::NoticeDetail { .. }
    ) {
        let value = match query {
            Query::NoticeChannels => super::notices::channels(),
            Query::Notices { channel, limit } => super::notices::list(&channel, limit).await?,
            Query::NoticeDetail { url } => super::notices::detail(&url).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::LibraryAreas { .. } | Query::LibrarySeats { .. }
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = super::library_booking::Client::connect(&account)?;
        let value = match query {
            Query::LibraryAreas { floor } => client.areas(&floor).await?,
            Query::LibrarySeats { area } => client.area_seats(&area).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::LibraryReservations | Query::LibraryBookingSeats { .. }
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let value = match query {
            Query::LibraryReservations => super::library_booking::my_reservations(&account).await?,
            Query::LibraryBookingSeats { floor, area } => {
                super::library_booking::seats(&account, &floor, &area).await?
            }
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::VenueList | Query::VenueSlots { .. } | Query::VenueOrders
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = super::venue::Client::connect(&account)?;
        let value = match query {
            Query::VenueList => client.venues().await?,
            Query::VenueSlots { venue, date } => client.slots(venue, &date).await?,
            Query::VenueOrders => client.orders().await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::AttendanceStreams { .. } | Query::AttendanceRecords { .. }
    ) {
        let client = super::attendance::Client::connect(account.ok_or("请先登录校园账号")?)?;
        let value = match query {
            Query::AttendanceStreams { start, end, page } => {
                client
                    .streams(start.as_deref(), end.as_deref(), page)
                    .await?
            }
            Query::AttendanceRecords { start, end, page } => {
                client.records(&start, &end, page).await?
            }
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::Fitness
            | Query::FitnessScore { .. }
            | Query::FitnessItem { .. }
            | Query::FitnessPlan
            | Query::FitnessSlots { .. }
            | Query::FitnessTips { .. }
            | Query::RunRules
            | Query::RunTerms
            | Query::RunTerm { .. }
            | Query::RunRecent
            | Query::RunDetail { .. }
            | Query::SportsCourse
            | Query::SportsCourseHomework { .. }
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let session = super::sports::Session::connect(&account).await?;
        let value = match query {
            Query::Fitness => json!({"rows": session.fitness().years().await?}),
            Query::FitnessScore { year } => session.fitness().score(&year).await?,
            Query::FitnessItem { item, year } => session.fitness().item(item, &year).await?,
            Query::FitnessPlan => session.fitness().plan().await?,
            Query::FitnessSlots {
                date,
                plan,
                location,
            } => {
                session
                    .fitness()
                    .plan_by_date(&date, &plan, &location)
                    .await?
            }
            Query::FitnessTips { school } => session.fitness().appointment_tips(&school).await?,
            Query::RunRules => session.run().rule().await?,
            Query::RunTerms => session.run().terms().await?,
            Query::RunTerm { term } => session.run().term(term.as_deref()).await?,
            Query::RunRecent => {
                return Err("个人近 7 天乐跑接口尚未确认，请先查看本学期数据".into())
            }
            Query::RunDetail { term } => session.run().term_detail(term.as_deref(), 1).await?,
            Query::SportsCourse => session.course().gym_score().await?,
            Query::SportsCourseHomework { course } => session.course().homework(&course).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(query, Query::Profile) {
        let account = account.ok_or("请先登录校园账号")?;
        return Ok((super::profile::query(&account).await?, None));
    }
    if matches!(
        query,
        Query::LmsCourses
            | Query::LmsActivities { .. }
            | Query::LmsActivity { .. }
            | Query::LmsSubmissions { .. }
            | Query::LmsOverview
            | Query::LmsTodos
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = match core {
            Some(session) => super::lms::Client::Core(session),
            None => super::lms::Client::connect(&account)?,
        };
        let value = match query {
            Query::LmsCourses => client.courses().await?,
            Query::LmsActivities { course } => client.activities(course).await?,
            Query::LmsActivity { activity } => client.activity(activity).await?,
            Query::LmsSubmissions { activity } => client.submissions(activity).await?,
            Query::LmsOverview => client.overview().await?,
            Query::LmsTodos => client.todos().await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::LeaveWindow | Query::LeaveFlowPreview { .. } | Query::Leaves { .. }
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = super::leave::Client::connect(&account)?;
        let value = match query {
            Query::LeaveWindow => client.semester_window().await?,
            Query::LeaveFlowPreview { leave_type } => client.flow_preview(&leave_type).await?,
            Query::Leaves { page, status } => client.list(page, status.as_deref()).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(
        query,
        Query::PortalTodos { .. } | Query::PortalMessages { .. }
    ) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = super::inbox::Client::connect(&account)?;
        let value = match query {
            Query::PortalTodos { page } => client.todos(page).await?,
            Query::PortalMessages { page } => client.messages(page).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(query, Query::Gste) {
        let account = account.ok_or("请先登录校园账号")?;
        let rows = super::gste::list(account).await?;
        return Ok((json!({"rows": rows}), None));
    }
    if matches!(query, Query::TextbookSearch { .. }) {
        let account = account.ok_or("请先登录校园账号")?;
        let value = match query {
            Query::TextbookSearch { keyword, page } => {
                super::textbook::search(&account, &keyword, page).await?
            }
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(query, Query::Coupons | Query::CouponDetail { .. }) {
        let account = account.ok_or("请先登录校园账号")?;
        let value = match query {
            Query::Coupons => super::coupon::list(&account).await?,
            Query::CouponDetail { card_id } => super::coupon::detail(&account, &card_id).await?,
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    if matches!(query, Query::Card | Query::CardTransactions { .. }) {
        let account = account.ok_or("请先登录校园账号")?;
        let client = super::card::Client::connect(&account).await?;
        let value = match query {
            Query::Card => client.info().await?,
            Query::CardTransactions { start, end, page } => {
                client.transactions(&start, &end, page).await?
            }
            _ => unreachable!(),
        };
        return Ok((value, None));
    }
    let account = account.ok_or("请先登录校园账号")?;
    if account.degree == "postgraduate" {
        return super::graduate::query(&account, query).await;
    }
    if matches!(query, Query::Grades { .. } | Query::Exams { .. }) {
        // Session cookies owned by Login Core never enter the persistent book.
        if let Some(session) = core {
            let value = academic_records(AcademicRead::Core(&session), query).await?;
            return Ok((value, None));
        }
        let client = Client::connect(account).await?;
        let value = academic_records(AcademicRead::Saved(&client), query).await?;
        return Ok((value, Some(client.transport.snapshot()?)));
    }
    let client = Client::connect(account).await?;
    let value = match query {
        Query::Grades { .. } | Query::Exams { .. } => unreachable!(),
        Query::Terms => {
            client.initialize_courses().await?;
            let rows = client
                .rows(
                    "/jwapp/sys/kcbcx/modules/bjkcb/xnxqcx.do",
                    "xnxqcx",
                    &[("*order".into(), "-DM".into())],
                )
                .await?;
            json!({"rows":rows.iter().map(|r|json!({"id":field(r,"DM"),"name":field(r,"MC")})).collect::<Vec<_>>()})
        }
        Query::Evaluations { term, finished } => {
            json!({"rows":super::evaluation::list(&client,term,finished).await?})
        }
        Query::RoomOptions => {
            client.student_role().await?;
            let campuses = client.rows(CAMPUS_CODES, "code", &[]).await?;
            let buildings = client
                .rows(
                    "/jwapp/code/551fbcc3-cf07-4566-af1e-fc7ce272ddc1.do",
                    "code",
                    &[],
                )
                .await?;
            let options = |rows: Vec<Value>| {
                rows.into_iter()
                    .map(|r| json!({"id":field(&r,"id"),"name":field(&r,"name")}))
                    .collect::<Vec<_>>()
            };
            json!({"campuses":options(campuses),"buildings":options(buildings)})
        }
        Query::Rooms {
            campus,
            building,
            date,
            start,
            end,
        } => {
            client.student_role().await?;
            let data = vec![
                ("XXXQDM".into(), campus),
                ("JXLDM".into(), building),
                ("KXRQ".into(), date),
                ("KSJC".into(), start.to_string()),
                ("JSJC".into(), end.to_string()),
            ];
            let rows = client
                .paged("/jwapp/sys/kxjas/modules/kxjscx/cxkxjs.do", "cxkxjs", &data)
                .await?;
            json!({"rows":rows.iter().filter(|r|!field(r,"JASLXDM").is_empty()&&!field(r,"JASMC").contains("测试专用")).map(|r|json!({"name":field(r,"JASMC"),"building":field(r,"JXLDM_DISPLAY"),"category":field(r,"JASLXDM_DISPLAY"),"capacity":r["SKZWS"],"campus":field(r,"XXXQDM_DISPLAY")})).collect::<Vec<_>>()})
        }
        Query::Courses { term, name, campus } => {
            client.initialize_courses().await?;
            let term = term_or_current(&client, term).await?;
            let mut filters = vec![
                condition("XNXQDM", &term),
                json!([condition("RWZTDM","1"),{"name":"RWZTDM","linkOpt":"or","builder":"isNull"}]),
            ];
            if !name.trim().is_empty() {
                let mut c = condition("KCM", name.trim());
                c["builder"] = json!("include");
                filters.push(c);
            }
            if !campus.is_empty() {
                filters.push(condition("XXXQDM", &campus));
            }
            let rows = client
                .paged(
                    "/jwapp/sys/kcbcx/modules/qxkcb/qxfbkccx.do",
                    "qxfbkccx",
                    &[("querySetting".into(), json!(filters).to_string())],
                )
                .await?;
            json!({"term":term,"rows":rows.iter().map(|r|json!({"code":field(r,"KCH"),"name":field(r,"KCM"),"class":field(r,"KXH"),"teachers":field(r,"SKJS"),"credits":r["XF"],"campus":field(r,"XXXQDM_DISPLAY"),"department":field(r,"KKDWDM_DISPLAY"),"timePlace":field(r,"YPSJDD")})).collect::<Vec<_>>()})
        }
        Query::Calendar => unreachable!(),
        Query::AttendanceStreams { .. } | Query::AttendanceRecords { .. } => unreachable!(),
        Query::Card | Query::CardTransactions { .. } => unreachable!(),
        Query::Fitness | Query::FitnessScore { .. } => unreachable!(),
        Query::Profile
        | Query::LmsCourses
        | Query::LmsActivities { .. }
        | Query::LmsActivity { .. }
        | Query::LmsSubmissions { .. }
        | Query::LmsOverview
        | Query::LmsTodos
        | Query::NoticeChannels
        | Query::Notices { .. }
        | Query::LibraryFloors
        | Query::LibraryAreas { .. }
        | Query::LibrarySeats { .. }
        | Query::VenueList
        | Query::VenueSlots { .. }
        | Query::VenueOrders
        | Query::LibraryReservations
        | Query::LibraryBookingSeats { .. }
        | Query::FitnessItem { .. }
        | Query::FitnessPlan
        | Query::FitnessSlots { .. }
        | Query::FitnessTips { .. }
        | Query::RunRules
        | Query::RunTerms
        | Query::RunTerm { .. }
        | Query::RunRecent
        | Query::RunDetail { .. }
        | Query::SportsCourse
        | Query::SportsCourseHomework { .. }
        | Query::Faculty { .. }
        | Query::YellowPage
        | Query::Bus { .. }
        | Query::LeaveWindow
        | Query::LeaveFlowPreview { .. }
        | Query::Leaves { .. }
        | Query::PortalTodos { .. }
        | Query::PortalMessages { .. }
        | Query::TextbookSearch { .. }
        | Query::Coupons
        | Query::CouponDetail { .. }
        | Query::NoticeDetail { .. }
        | Query::Gste => unreachable!(),
    };
    Ok((value, Some(client.transport.snapshot()?)))
}

// The typed summaries omit grade IDs, course categories and exam campuses.
// Both session sources must produce exactly the same Launcher response.
async fn academic_records(client: AcademicRead<'_>, query: Query) -> Result<Value, String> {
    Ok(match query {
        Query::Grades { term } => {
            let mut filters = vec![condition("SFYX", "1")];
            if let Some(t) = term {
                filters.push(condition("XNXQDM", &t));
            }
            let rows = client
                .paged(
                    "/jwapp/sys/cjcx/modules/cjcx/xscjcx.do",
                    "xscjcx",
                    &[("querySetting".into(), json!(filters).to_string())],
                )
                .await?;
            json!({"rows":rows.iter().map(grade).collect::<Vec<_>>()})
        }
        Query::Exams { term } => {
            let term = match term {
                Some(term) => term,
                None => client.term().await?,
            };
            let rows = client
                .paged(
                    "/jwapp/sys/studentWdksapApp/modules/wdksap/wdksap.do",
                    "wdksap",
                    &[
                        ("XNXQDM".into(), term.clone()),
                        ("*order".into(), "-KSRQ,-KSSJMS".into()),
                    ],
                )
                .await?;
            // Some exam responses contain only the campus code. Resolve all rows
            // with one optional lookup, never lose the schedule if it fails.
            let codes = if rows.iter().any(|r| {
                field(r, "XXXQDM_DISPLAY").trim().is_empty() && !field(r, "XXXQDM").is_empty()
            }) {
                client.campus_codes().await.unwrap_or_default()
            } else {
                Vec::new()
            };
            let exams = rows
                .iter()
                .map(|r| {
                    json!({
                        "course": field(r,"KCM"), "date": field(r,"KSRQ"),
                        "time": field(r,"KSSJMS"), "location": field(r,"JASMC"),
                        "seat": field(r,"ZWH"), "campus": exam_campus(r, &codes)
                    })
                })
                .collect::<Vec<_>>();
            json!({"term":term,"rows":exams})
        }
        _ => unreachable!(),
    })
}

fn exam_campus(row: &Value, codes: &[Value]) -> String {
    let name = field(row, "XXXQDM_DISPLAY");
    if !name.trim().is_empty() {
        return name;
    }
    let code = field(row, "XXXQDM");
    codes
        .iter()
        .find(|c| !code.is_empty() && field(c, "id") == code)
        .map(|c| field(c, "name"))
        .unwrap_or_default()
}

async fn term_or_current(client: &Client, term: Option<String>) -> Result<String, String> {
    match term {
        Some(t) => Ok(t),
        None => client.term().await,
    }
}
fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str().and_then(|v| v.parse::<f64>().ok()))
        .filter(|n| n.is_finite() && *n >= 0.0)
}
fn grade(row: &Value) -> Value {
    json!({"id":field(row,"WID"),"name":field(row,"KCM"),"code":field(row,"KCH"),"term":field(row,"XNXQDM"),"credits":number(&row["XF"]),"score":field(row,"ZCJ"),"gpa":number(&row["XFJD"]),"category":field(row,"KCXZDM_DISPLAY"),"passed":match field(row,"SFJG").as_str(){"1"=>Some(true),"0"=>Some(false),_=>None}})
}
const CALENDAR: &str = "https://dean.xjtu.edu.cn/xxfw/xl.htm";
async fn calendar() -> Result<Value, String> {
    let transport = Transport::new(None)?;
    let page = transport
        .page(
            &Url::parse(CALENDAR).unwrap(),
            AccessMode::Direct,
            "undergraduate",
        )
        .await?;
    Ok(json!({"rows":calendar_images(&page.html)}))
}
fn calendar_images(html: &str) -> Vec<Value> {
    let doc = Html::parse_document(html);
    let anchor = Selector::parse("a[href]").unwrap();
    let image = Selector::parse("img").unwrap();
    let year = regex::Regex::new(r"\d{4}-\d{4}").unwrap();
    let mut seen = std::collections::HashSet::new();
    doc.select(&anchor)
        .filter(|a| a.select(&image).next().is_some())
        .filter_map(|a| {
            let mut url = Url::parse(CALENDAR)
                .ok()?
                .join(a.value().attr("href")?)
                .ok()?;
            if url.scheme() == "http" {
                url.set_scheme("https").ok()?;
            }
            if !network::campus_web_url(&url)
                || ![".jpg", ".jpeg", ".png"]
                    .iter()
                    .any(|ext| url.path().to_ascii_lowercase().ends_with(ext))
                || !seen.insert(url.to_string())
            {
                return None;
            }
            let title = a.value().attr("title").unwrap_or("");
            let label = year
                .find(title)
                .or_else(|| year.find(url.path()))
                .map(|v| v.as_str().to_string());
            Some(json!({"year":label,"url":url.as_str()}))
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exam_campus_prefers_display_and_only_resolves_matching_codes() {
        let codes = [json!({"id":"1","name":"甲校区"})];
        assert_eq!(exam_campus(&json!({"XXXQDM":1}), &codes), "甲校区");
        assert_eq!(
            exam_campus(&json!({"XXXQDM":"1","XXXQDM_DISPLAY":"乙校区"}), &codes),
            "乙校区"
        );
        assert_eq!(exam_campus(&json!({"XXXQDM":"01"}), &codes), "");
        assert_eq!(exam_campus(&json!({"XXXQDM":1}), &[]), "");
    }

    #[test]
    fn cache_ttl_keeps_live_pages_short_and_evaluations_uncached() {
        assert_eq!(Query::Terms.cache_ttl(), Some(86_400));
        assert_eq!(
            Query::LibrarySeats {
                area: "A101".into()
            }
            .cache_ttl(),
            Some(30)
        );
        assert_eq!(
            Query::Evaluations {
                term: None,
                finished: false
            }
            .cache_ttl(),
            None
        );
    }
    #[test]
    fn validates_query_before_any_network() {
        assert!(validate_term("2026-2027-1").is_ok());
        for bad in ["2026-2028-1", "2026-2027-0", "../", "x-1-1"] {
            assert!(validate_term(bad).is_err());
        }
        assert!(valid_date("2024-02-29"));
        assert!(!valid_date("2026-02-29"));
        assert!(!valid_date("2026-04-31"));
    }
    #[test]
    fn fitness_item_requires_a_known_item_and_year() {
        assert!(Query::FitnessItem {
            item: 1,
            year: "2025".into()
        }
        .validate()
        .is_ok());
        for item in [0, 8] {
            assert!(Query::FitnessItem {
                item,
                year: "2025".into()
            }
            .validate()
            .is_err());
        }
        assert!(Query::FitnessItem {
            item: 2,
            year: "25".into()
        }
        .validate()
        .is_err());
    }
    #[test]
    fn grade_preserves_text_scores_and_unknowns() {
        let g = grade(&json!({"KCM":"Test","ZCJ":"A＋","XF":"2.5","XFJD":null}));
        assert_eq!(g["score"], "A＋");
        assert_eq!(g["credits"], 2.5);
        assert!(g["gpa"].is_null());
        assert!(g["passed"].is_null());
    }
    #[test]
    fn calendar_filters_links_and_never_invents_years() {
        let rows = calendar_images(
            r#"<a href='/2026-2027.jpg'><img src='thumb.png'></a><a href='/2026-2027.jpg'><img></a><a href='https://evil.test/a.png'><img></a><a href='/old.png'><img></a>"#,
        );
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0]["year"], "2026-2027");
        assert!(rows[1]["year"].is_null());
    }
}
