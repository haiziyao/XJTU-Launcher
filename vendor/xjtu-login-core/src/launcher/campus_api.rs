//! Broad inputs for Launcher commands and other campus clients.

use super::{
    accounts::{Account, Session},
    campus, school,
    session::{self, Service},
};
use serde_json::{Value, json};

pub use school::{Query, evaluation, gste, leave::Apply, lms::Homework};

/// Existing campus queries plus data used by Launcher-specific entry points.
pub enum Read {
    Query(Query),
    Timetable,
    LmsWorkbench,
    LmsReplay { activity: u64 },
    LmsFile { upload: u64 },
    VenueCaptcha,
    MobileGrades,
}

impl From<Query> for Read {
    fn from(query: Query) -> Self {
        Self::Query(query)
    }
}

/// Requests that can change remote state. Call with confirmation only after
/// the application has shown the user the intent and collected approval.
pub enum Operation {
    Homework(Homework),
    LibraryBook {
        seat: String,
        area: String,
    },
    LibraryChange {
        seat: String,
        area: String,
    },
    LibraryAction {
        action: String,
        reservation: String,
    },
    LeaveApply(Apply),
    LeaveWithdraw {
        id: String,
    },
    LeaveCancel {
        id: String,
    },
    LeaveUpload {
        filename: String,
        bytes: Vec<u8>,
        mime: String,
    },
    VenueBook {
        venue: u64,
        slots: Vec<u64>,
        captcha: String,
    },
    VenueCancel {
        order: String,
    },
    FitnessBook {
        class: String,
        time: String,
        location: String,
    },
    FitnessCancel {
        class: String,
        time: String,
        location: String,
    },
}

/// Execute a read and persist refreshed cookies to the supplied in-memory
/// account. If its site session expired, renew it and restart the read once.
pub async fn read(
    mut account: Option<&mut Account>,
    request: impl Into<Read>,
    device_id: &str,
) -> Result<Value, String> {
    let request = request.into();
    let service = match &request {
        Read::Query(query) => service_for_query(query),
        Read::Timetable | Read::MobileGrades => Some(Service::Main),
        Read::LmsWorkbench | Read::LmsReplay { .. } | Read::LmsFile { .. } => Some(Service::Lms),
        Read::VenueCaptcha => Some(Service::Venue),
    };
    let (mut data, cookies) = match read_once(account.as_deref(), &request, device_id).await {
        Err(error) if service.is_some_and(|site| session::is_login_error(site, &error)) => {
            let current = account.as_deref_mut().ok_or("请先登录校园账号")?;
            session::renew(current, service.unwrap(), device_id).await?;
            read_once(Some(current), &request, device_id).await?
        }
        result => result?,
    };
    if let Some(current) = account {
        if let Some(cookies) = cookies {
            current.cookies = cookies;
        }
        if matches!(request, Read::Query(Query::Grades { .. })) {
            supplement_grades(current, device_id, &mut data).await;
        }
    }
    Ok(data)
}

async fn read_once(
    account: Option<&Account>,
    request: &Read,
    device_id: &str,
) -> Result<(Value, Option<String>), String> {
    if let Read::Query(query) = request {
        return school::query(account.cloned(), query.clone()).await;
    }
    let account = account.ok_or("请先登录校园账号")?;
    let data = match request {
        Read::Query(_) => unreachable!(),
        Read::Timetable => encode(campus::timetable(&Session::from(account)).await?)?,
        Read::LmsWorkbench => school::lms::Client::connect(account)?.workbench().await?,
        Read::LmsReplay { activity } => encode(
            school::lms::Client::connect(account)?
                .replay_videos(*activity)
                .await?,
        )?,
        Read::LmsFile { upload } => json!({
            "url": school::lms::Client::connect(account)?.open_file(*upload).await?.as_str(),
        }),
        Read::VenueCaptcha => json!({
            "image": school::venue::Client::connect(account)?.captcha().await?,
        }),
        Read::MobileGrades => json!({
            "rows": school::jwapp::extra_grades(account, device_id).await?,
        }),
    };
    Ok((data, None))
}

fn encode(data: impl serde::Serialize) -> Result<Value, String> {
    serde_json::to_value(data).map_err(|_| "无法编码校园服务响应".into())
}

/// Run a preview or a confirmed write, with no replay after dispatch.
pub async fn operate(account: &Account, action: Operation, confirm: bool) -> Result<Value, String> {
    match action {
        Operation::Homework(homework) => {
            let lms = school::lms::Client::connect(account)?;
            if confirm {
                lms.homework_submit(&homework).await
            } else {
                lms.homework_preview(&homework).await
            }
        }
        Operation::LibraryBook { seat, area } => {
            school::library_booking::book(account, &seat, &area, confirm).await
        }
        Operation::LibraryChange { seat, area } => {
            school::library_booking::change(account, &seat, &area, confirm).await
        }
        Operation::LibraryAction {
            action,
            reservation,
        } => school::library_booking::action(account, &action, &reservation, confirm).await,
        Operation::LeaveApply(request) => {
            school::leave::Client::connect(account)?
                .apply(&request, confirm)
                .await
        }
        Operation::LeaveWithdraw { id } => {
            school::leave::Client::connect(account)?
                .withdraw(&id, confirm)
                .await
        }
        Operation::LeaveCancel { id } => {
            school::leave::Client::connect(account)?
                .cancel(&id, confirm)
                .await
        }
        Operation::LeaveUpload {
            filename,
            bytes,
            mime,
        } => {
            if bytes.is_empty() || bytes.len() > 20 * 1024 * 1024 {
                return Err("请假附件必须是 20 MB 以内的文件".into());
            }
            if !confirm {
                return Ok(json!({"preview": true, "name": filename, "size": bytes.len()}));
            }
            school::leave::Client::connect(account)?
                .upload_evidence(&filename, bytes, &mime)
                .await
        }
        Operation::VenueBook {
            venue,
            slots,
            captcha,
        } => {
            if venue == 0 || slots.is_empty() || slots.len() > 8 {
                return Err("请选择有效的场馆和时段".into());
            }
            if !confirm {
                return Ok(json!({"preview": true, "venue": venue, "stocks": slots}));
            }
            school::venue::Client::connect(account)?
                .book(venue, &slots, &captcha)
                .await
        }
        Operation::VenueCancel { order } => {
            if order.trim().is_empty() {
                return Err("缺少订单编号".into());
            }
            if !confirm {
                return Ok(json!({"preview": true, "orderId": order}));
            }
            school::venue::Client::connect(account)?
                .cancel(&order)
                .await
        }
        Operation::FitnessBook {
            class,
            time,
            location,
        } => fitness(account, &class, &time, &location, confirm, false).await,
        Operation::FitnessCancel {
            class,
            time,
            location,
        } => fitness(account, &class, &time, &location, confirm, true).await,
    }
}

async fn fitness(
    account: &Account,
    class: &str,
    time: &str,
    location: &str,
    confirm: bool,
    cancel: bool,
) -> Result<Value, String> {
    if [class, time, location]
        .iter()
        .any(|part| part.trim().is_empty() || part.len() > 64)
    {
        return Err("体测预约参数无效".into());
    }
    if !confirm {
        return Ok(
            json!({"preview": true, "classId": class, "classTime": time, "locationId": location}),
        );
    }
    let session = school::sports::Session::connect(account).await?;
    let fitness = session.fitness();
    if cancel {
        fitness.cancel_appointment(class, time, location).await
    } else {
        fitness.appoint(class, time, location).await
    }
}

pub fn service_for_query(query: &school::Query) -> Option<session::Service> {
    use school::Query as Q;
    use session::Service as S;
    Some(match query {
        Q::Card | Q::CardTransactions { .. } => S::Direct,
        Q::Profile => S::Profile,
        Q::Fitness
        | Q::FitnessScore { .. }
        | Q::FitnessPlan
        | Q::FitnessSlots { .. }
        | Q::FitnessTips { .. }
        | Q::FitnessItem { .. }
        | Q::RunRules
        | Q::RunTerms
        | Q::RunTerm { .. }
        | Q::RunRecent
        | Q::RunDetail { .. }
        | Q::SportsCourse
        | Q::SportsCourseHomework { .. } => S::Fitness,
        Q::LmsCourses
        | Q::LmsActivities { .. }
        | Q::LmsActivity { .. }
        | Q::LmsSubmissions { .. }
        | Q::LmsOverview
        | Q::LmsTodos => S::Lms,
        Q::LibraryAreas { .. }
        | Q::LibrarySeats { .. }
        | Q::LibraryReservations
        | Q::LibraryBookingSeats { .. } => S::Library,
        Q::VenueList | Q::VenueSlots { .. } | Q::VenueOrders => S::Venue,
        Q::TextbookSearch { .. } => S::Textbook,
        Q::Coupons | Q::CouponDetail { .. } => S::Coupon,
        Q::PortalTodos { .. } | Q::PortalMessages { .. } => S::Portal,
        Q::Gste => S::Gste,
        Q::Grades { .. }
        | Q::Exams { .. }
        | Q::Terms
        | Q::Evaluations { .. }
        | Q::RoomOptions
        | Q::Rooms { .. }
        | Q::Courses { .. }
        | Q::AttendanceStreams { .. }
        | Q::AttendanceRecords { .. }
        | Q::LeaveWindow
        | Q::LeaveFlowPreview { .. }
        | Q::Leaves { .. } => S::Main,
        Q::Calendar
        | Q::NoticeChannels
        | Q::Notices { .. }
        | Q::NoticeDetail { .. }
        | Q::LibraryFloors
        | Q::Faculty { .. }
        | Q::YellowPage
        | Q::Bus { .. } => return None,
    })
}

async fn supplement_grades(account: &Account, visitor: &str, data: &mut serde_json::Value) {
    let Ok(extra) = school::jwapp::extra_grades(account, visitor).await else {
        return;
    };
    let Some(rows) = data
        .get_mut("rows")
        .and_then(serde_json::Value::as_array_mut)
    else {
        return;
    };
    let mut seen: std::collections::HashSet<(String, String)> = rows
        .iter()
        .filter_map(|row| {
            let term = row["term"].as_str()?.trim();
            let name = row["name"].as_str()?.trim();
            (!term.is_empty() && !name.is_empty()).then(|| (term.to_string(), name.to_string()))
        })
        .collect();
    for row in extra {
        let term = row["term"].as_str().unwrap_or_default().trim().to_string();
        let name = row["name"].as_str().unwrap_or_default().trim().to_string();
        if term.is_empty() || name.is_empty() {
            continue;
        }
        if seen.insert((term, name)) {
            rows.push(row);
        }
    }
}
