//! Campus write commands: venues, library seats, leave requests, and fitness bookings.

use super::{require_school_feature, school_account};
use crate::*;
use tauri::{Manager, WebviewWindow};

/// 场馆预约验证码。只在场馆要求验证码时由页面按需拉取。
#[tauri::command]
pub(crate) async fn venue_captcha(
    window: WebviewWindow,
    app: tauri::AppHandle,
) -> Result<String, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "venues")?;
    let state = app.state::<AppState>();
    let (account, _) = school_account(&app, &state).await?;
    school::venue::Client::connect(&account)?.captcha().await
}

/// 场馆取消预约。`confirm=false` 只回显订单，确认后才提交。
pub(crate) async fn venue_cancel_inner(
    app: &tauri::AppHandle,
    order_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "venues")?;
    if order_id.trim().is_empty() {
        return Err("缺少订单编号".into());
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "orderId": order_id,
            "message": "确认后才会取消场馆预订，取消不可撤回"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let result = school::venue::Client::connect(&account)?
        .cancel(&order_id)
        .await?;
    if generation != state.login().generation() {
        return Err("账号已切换，请重新查询".into());
    }
    Ok(result)
}

#[tauri::command]
pub(crate) async fn venue_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    order_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    venue_cancel_inner(&app, order_id, confirm).await
}

/// 图书馆预约/换座/签到等写操作。`confirm=false` 只回显参数。
pub(crate) async fn library_write(
    app: &tauri::AppHandle,
    kind: &str,
    seat: String,
    area: String,
    reserve_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "library")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    match kind {
        "book" => school::library_booking::book(&account, &seat, &area, confirm).await,
        "change" => school::library_booking::change(&account, &seat, &area, confirm).await,
        "action" => school::library_booking::action(&account, &seat, &reserve_id, confirm).await,
        _ => Err("图书馆操作类型无效".into()),
    }
}

#[tauri::command]
pub(crate) async fn library_book(
    window: WebviewWindow,
    app: tauri::AppHandle,
    seat: String,
    area: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "book", seat, area, String::new(), confirm).await
}

#[tauri::command]
pub(crate) async fn library_change(
    window: WebviewWindow,
    app: tauri::AppHandle,
    seat: String,
    area: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "change", seat, area, String::new(), confirm).await
}

#[tauri::command]
pub(crate) async fn library_action(
    window: WebviewWindow,
    app: tauri::AppHandle,
    kind: String,
    reserve_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    library_write(&app, "action", kind, String::new(), reserve_id, confirm).await
}

/// 请假申请。`confirm=false` 只做参数校验和流程预览，不提交。
pub(crate) async fn leave_apply_inner(
    app: &tauri::AppHandle,
    request: school::leave::Apply,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .apply(&request, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_apply(
    window: WebviewWindow,
    app: tauri::AppHandle,
    request: school::leave::Apply,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_apply_inner(&app, request, confirm).await
}

pub(crate) async fn leave_withdraw_inner(
    app: &tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .withdraw(&id, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_withdraw(
    window: WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_withdraw_inner(&app, id, confirm).await
}

pub(crate) async fn leave_cancel_inner(
    app: &tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "leave")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::leave::Client::connect(&account)?
        .cancel(&id, confirm)
        .await
}

#[tauri::command]
pub(crate) async fn school_leave_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    leave_cancel_inner(&app, id, confirm).await
}

/// 上传请假附件。只接受用户明确选择的本地普通文件，上限 20 MB。
#[tauri::command]
pub(crate) async fn school_leave_upload(
    window: WebviewWindow,
    app: tauri::AppHandle,
    path: String,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "leave")?;
    let source = std::path::Path::new(&path);
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or("请假附件路径无效")?
        .to_string();
    let meta = tokio::fs::metadata(source)
        .await
        .map_err(|_| "无法读取请假附件")?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > 20 * 1024 * 1024 {
        return Err("请假附件必须是 20 MB 以内的普通文件".into());
    }
    let mime = match source
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "pdf" => "application/pdf",
        _ => "application/octet-stream",
    };
    let bytes = tokio::fs::read(source)
        .await
        .map_err(|_| "无法读取请假附件")?;
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(&app, &state).await?;
    school::leave::Client::connect(&account)?
        .upload_evidence(&name, bytes, mime)
        .await
}

/// 场馆预约写操作。`confirm=false` 只回显选择；确认后才向场馆提交。
pub(crate) async fn venue_book_inner(
    app: &tauri::AppHandle,
    venue: u64,
    stocks: Vec<u64>,
    captcha: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "venues")?;
    if venue == 0 || stocks.is_empty() || stocks.len() > 8 {
        return Err("请选择有效的场馆和时段".into());
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "venue": venue,
            "stocks": stocks,
            "message": "确认后才会向场馆提交预约"
        }));
    }
    let state = app.state::<AppState>();
    let (account, _) = school_account(app, &state).await?;
    school::venue::Client::connect(&account)?
        .book(venue, &stocks, &captcha)
        .await
}

#[tauri::command]
pub(crate) async fn venue_book(
    window: WebviewWindow,
    app: tauri::AppHandle,
    venue: u64,
    stocks: Vec<u64>,
    captcha: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    venue_book_inner(&app, venue, stocks, captcha, confirm).await
}

/// 体测预约写操作。`confirm=false` 只回显参数，不请求学校；确认后才提交。
pub(crate) async fn fitness_appoint_inner(
    app: &tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "fitness")?;
    for value in [&class_id, &class_time, &location_id] {
        if value.trim().is_empty() || value.len() > 64 {
            return Err("体测预约参数无效".into());
        }
    }
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "classId": class_id,
            "classTime": class_time,
            "locationId": location_id,
            "message": "确认后才会向学校提交体测预约"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::sports::Session::connect(&account)
        .await?
        .fitness()
        .appoint(&class_id, &class_time, &location_id)
        .await
}

#[tauri::command]
pub(crate) async fn fitness_appoint(
    window: WebviewWindow,
    app: tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    fitness_appoint_inner(&app, class_id, class_time, location_id, confirm).await
}

/// 取消体测预约。结果不明时不自动重试，由页面提示刷新学校状态。
pub(crate) async fn fitness_cancel_inner(
    app: &tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "fitness")?;
    if !confirm {
        return Ok(serde_json::json!({
            "preview": true,
            "classId": class_id,
            "classTime": class_time,
            "locationId": location_id,
            "message": "确认后才会取消体测预约，取消不可撤回"
        }));
    }
    let state = app.state::<AppState>();
    let _guard = state.school_lock.lock().await;
    let (account, _) = school_account(app, &state).await?;
    school::sports::Session::connect(&account)
        .await?
        .fitness()
        .cancel_appointment(&class_id, &class_time, &location_id)
        .await
}

#[tauri::command]
pub(crate) async fn fitness_cancel(
    window: WebviewWindow,
    app: tauri::AppHandle,
    class_id: String,
    class_time: String,
    location_id: String,
    confirm: bool,
) -> Result<serde_json::Value, String> {
    crate::main_only(&window)?;
    fitness_cancel_inner(&app, class_id, class_time, location_id, confirm).await
}
