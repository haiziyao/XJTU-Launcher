//! Tauri commands for the accounts domain.

use crate::*;
use serde::Serialize;
use std::sync::atomic::Ordering;
use tauri::{Emitter, WebviewWindow};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AccountStatus {
    connected: bool,
    degree: Option<String>,
    name: Option<String>,
    student_id: Option<String>,
    avatar: Option<String>,
    api_key_set: bool,
    /// Current access mode: some services are only reachable directly.
    access_mode: Option<network::AccessMode>,
    /// Whether this account also holds a direct session for card/fitness.
    direct_session: bool,
}

#[tauri::command]
pub(crate) async fn account_status(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<AccountStatus, String> {
    main_only(&window)?;
    let active = state
        .login()
        .snapshot()
        .await
        .ok()
        .map(|snapshot| snapshot.account);
    let path = accounts_path(&app)?;
    let legacy = if !path.exists() {
        vault::session()?
    } else {
        None
    };
    let access_mode = active
        .as_ref()
        .map(|account| account.mode)
        .or_else(|| legacy.as_ref().map(|session| session.mode));
    let direct_session = active
        .as_ref()
        .and_then(|account| account.direct_cookies.as_ref())
        .is_some();
    Ok(AccountStatus {
        connected: active.is_some() || legacy.is_some(),
        degree: active
            .as_ref()
            .map(|a| a.degree.clone())
            .or_else(|| legacy.map(|s| s.degree)),
        name: active.as_ref().and_then(|a| a.name.clone()),
        student_id: active.as_ref().and_then(|a| a.student_id.clone()),
        avatar: active.as_ref().and_then(|a| a.avatar.clone()),
        api_key_set: vault::api_key_set()?,
        access_mode,
        direct_session,
    })
}

#[derive(Clone, Serialize)]
pub(crate) struct AuthEvent {
    state: &'static str,
    message: String,
}
pub(crate) fn account_changed(app: &tauri::AppHandle, message: &str) {
    let _ = app.emit_to(
        "main",
        "campus-auth",
        AuthEvent {
            state: "success",
            message: message.into(),
        },
    );
}

#[tauri::command]
pub(crate) async fn start_account_login(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    degree: String,
    request_id: String,
) -> Result<auth::View, String> {
    main_only(&window)?;
    campus::domain(&degree)?;
    let token = state.auth.reserve(&request_id)?;
    let result = async {
        let visitor = device_visitor(&app)?;
        auth::Login::begin(degree, visitor).await
    }
    .await;
    state.auth.complete(&request_id, &token, result)
}

#[tauri::command]
pub(crate) async fn advance_account_login(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    flow_id: String,
    action: auth::Action,
) -> Result<auth::View, String> {
    main_only(&window)?;
    let handle = state.auth.get(&flow_id)?;
    let mut login = handle.login.lock().await;
    if handle.cancelled.load(Ordering::SeqCst) {
        return Err("登录已取消".into());
    }
    // Retry a failed local persistence operation without submitting school credentials again.
    if login.completed.is_none() {
        let action = match action {
            auth::Action::SavedCredentials {
                account_id,
                captcha,
                remember_password,
                trust_device,
            } => {
                let record = state
                    .login()
                    .account(&account_id)
                    .await
                    .ok_or("校园账号不存在")?;
                if record.degree != login.degree() {
                    return Err("所选账号身份与当前登录不匹配".into());
                }
                let password = record
                    .password
                    .as_ref()
                    .ok_or("此账号未保存密码，请输入密码")?;
                auth::Action::Credentials {
                    username: record.username.clone(),
                    password: password.0.clone(),
                    remember_password,
                    captcha,
                    trust_device,
                }
            }
            other => other,
        };
        login.act(action).await?;
    }
    if handle.cancelled.load(Ordering::SeqCst) {
        return Err("登录已取消".into());
    }
    if let Some(account) = login.completed.clone() {
        if handle.cancelled.load(Ordering::SeqCst) {
            return Err("登录已取消".into());
        }
        state.login().upsert(account).await?;
        campus_browser::close_all(&app)?;
        login.completed = None;
        state.auth.cancel(&flow_id)?;
        account_changed(&app, "校园账号已添加");
    }
    Ok(login.view())
}

/// Fetches a QR image for the scan login bound to this flow's CAS session.
#[tauri::command]
pub(crate) async fn account_login_qr(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    flow_id: String,
) -> Result<String, String> {
    main_only(&window)?;
    let handle = state.auth.get(&flow_id)?;
    let login = handle.login.lock().await;
    login.qrcode().await
}

#[tauri::command]
pub(crate) async fn account_login_captcha(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    flow_id: String,
) -> Result<String, String> {
    main_only(&window)?;
    let handle = state.auth.get(&flow_id)?;
    let login = handle.login.lock().await;
    if handle.cancelled.load(Ordering::SeqCst) {
        return Err("登录已取消".into());
    }
    let image = login.captcha().await?;
    if handle.cancelled.load(Ordering::SeqCst) {
        return Err("登录已取消".into());
    }
    Ok(image)
}

#[tauri::command]
pub(crate) async fn account_login_state(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    flow_id: String,
) -> Result<auth::View, String> {
    main_only(&window)?;
    let handle = state.auth.get(&flow_id)?;
    let login = handle.login.lock().await;
    if handle.cancelled.load(Ordering::SeqCst) {
        return Err("登录已取消".into());
    }
    Ok(login.view())
}

#[tauri::command]
pub(crate) async fn forget_account_password(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    state.auth.cancel_all();
    state.login().forget_password(&account_id).await?;
    account_changed(&app, "已删除保存的密码");
    Ok(())
}

#[tauri::command]
pub(crate) async fn cancel_account_login(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    flow_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    state.auth.cancel(&flow_id)
}

#[tauri::command]
pub(crate) async fn list_accounts(
    _app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<accounts::AccountList, String> {
    main_only(&window)?;
    Ok(state.login().view().await)
}

#[tauri::command]
pub(crate) async fn switch_account(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    state.login().switch(&account_id).await?;
    campus_browser::close_all(&app)?;
    account_changed(&app, "已切换校园账号");
    Ok(())
}

#[tauri::command]
pub(crate) async fn remove_account(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    let was_active = state.login().remove(&account_id).await?;
    if was_active {
        campus_browser::close_all(&app)?;
    }
    state.auth.cancel_all();
    // Stored campus results and local timetable edits go with the account;
    // failures must not block removal.
    cache::purge(&app, &account_id);
    let _ = timetable_custom::purge(&app, &account_id);
    account_changed(&app, "已移除校园账号");
    Ok(())
}

#[tauri::command]
pub(crate) async fn set_account_avatar(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    account_id: String,
    path: Option<String>,
) -> Result<accounts::Profile, String> {
    main_only(&window)?;
    let avatar = path
        .map(|p| accounts::avatar(std::path::Path::new(&p)))
        .transpose()?;
    let profile = state
        .login()
        .patch_account(&account_id, None, |account| {
            account.avatar = avatar;
            Ok(accounts::Profile::from(&*account))
        })
        .await?;
    account_changed(&app, "头像已更新");
    Ok(profile)
}

#[tauri::command]
pub(crate) async fn logout(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    main_only(&window)?;
    state.auth.cancel_all();
    campus_browser::close_all(&app)?;
    state.login().logout().await?;
    vault::delete("campus-session")?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn save_api_key(window: WebviewWindow, key: String) -> Result<(), String> {
    main_only(&window)?;
    vault::save_api_key(&key)
}
