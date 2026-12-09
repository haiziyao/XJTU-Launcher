//! Tauri commands for the community admin panel.

use crate::features::admin;
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) async fn admin_me(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    admin::admin_me(window, app, state).await
}

#[tauri::command]
pub(crate) async fn admin_users(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    q: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    admin::admin_users(window, app, state, q, limit, offset).await
}

#[tauri::command]
pub(crate) async fn admin_set_user_disabled(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
    disabled: bool,
) -> Result<(), String> {
    admin::admin_set_user_disabled(window, app, state, stu_id, disabled).await
}

#[tauri::command]
pub(crate) async fn admin_delete_user(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<(), String> {
    admin::admin_delete_user(window, app, state, stu_id).await
}

#[tauri::command]
pub(crate) async fn admin_tokens(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<Value, String> {
    admin::admin_tokens(window, app, state, stu_id).await
}

#[tauri::command]
pub(crate) async fn admin_revoke_token(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    prefix: String,
) -> Result<(), String> {
    admin::admin_revoke_token(window, app, state, prefix).await
}

#[tauri::command]
pub(crate) async fn admin_status(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    admin::admin_status(window, app, state).await
}

#[tauri::command]
pub(crate) async fn admin_content(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    admin::admin_content(window, app, state).await
}

#[tauri::command]
pub(crate) async fn admin_admins(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    admin::admin_admins(window, app, state).await
}

#[tauri::command]
pub(crate) async fn admin_bind(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    student_no: String,
) -> Result<(), String> {
    admin::admin_bind(window, app, state, student_no).await
}

#[tauri::command]
pub(crate) async fn admin_unbind(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    stu_id: String,
) -> Result<(), String> {
    admin::admin_unbind(window, app, state, stu_id).await
}
