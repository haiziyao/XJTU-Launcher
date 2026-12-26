//! Tauri commands for the Team Work plugin.

use crate::features::teamwork::{self, TeamExperimentInput, TeamTodoInput, TeamTodoPatch};
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) async fn teamwork_organizations(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    teamwork::teamwork_organizations(window, app, state).await
}

#[tauri::command]
pub(crate) async fn teamwork_create_org(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    name: String,
    project_name: Option<String>,
) -> Result<Value, String> {
    teamwork::teamwork_create_org(window, app, state, name, project_name).await
}

#[tauri::command]
pub(crate) async fn teamwork_delete_org(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<(), String> {
    teamwork::teamwork_delete_org(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_members(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_members(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_add_member(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    student_no: String,
) -> Result<Value, String> {
    teamwork::teamwork_add_member(window, app, state, org_id, student_no).await
}

#[tauri::command]
pub(crate) async fn teamwork_remove_member(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    stu_id: String,
) -> Result<(), String> {
    teamwork::teamwork_remove_member(window, app, state, org_id, stu_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_last_org(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Option<String>, String> {
    teamwork::teamwork_last_org(window, app).await
}

#[tauri::command]
pub(crate) async fn teamwork_set_last_org(
    window: WebviewWindow,
    app: AppHandle,
    org_id: String,
) -> Result<(), String> {
    teamwork::teamwork_set_last_org(window, app, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_project(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_project(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_experiments(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    q: Option<String>,
) -> Result<Value, String> {
    teamwork::teamwork_experiments(window, app, state, org_id, q).await
}

#[tauri::command]
pub(crate) async fn teamwork_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    id: String,
) -> Result<Value, String> {
    teamwork::teamwork_experiment(window, app, state, org_id, id).await
}

#[tauri::command]
pub(crate) async fn teamwork_create_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    input: TeamExperimentInput,
) -> Result<Value, String> {
    teamwork::teamwork_create_experiment(window, app, state, input).await
}

#[tauri::command]
pub(crate) async fn teamwork_update_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
    input: TeamExperimentInput,
) -> Result<Value, String> {
    teamwork::teamwork_update_experiment(window, app, state, id, input).await
}

#[tauri::command]
pub(crate) async fn teamwork_delete_experiment(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    id: String,
) -> Result<Value, String> {
    teamwork::teamwork_delete_experiment(window, app, state, org_id, id).await
}

#[tauri::command]
pub(crate) async fn teamwork_todos(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_todos(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_create_todo(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    input: TeamTodoInput,
) -> Result<Value, String> {
    teamwork::teamwork_create_todo(window, app, state, input).await
}

#[tauri::command]
pub(crate) async fn teamwork_patch_todo(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
    patch: TeamTodoPatch,
) -> Result<Value, String> {
    teamwork::teamwork_patch_todo(window, app, state, id, patch).await
}

#[tauri::command]
pub(crate) async fn teamwork_files(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    q: Option<String>,
    kind: Option<String>,
) -> Result<Value, String> {
    teamwork::teamwork_files(window, app, state, org_id, q, kind).await
}

#[tauri::command]
pub(crate) async fn teamwork_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_storage(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_upload_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    path: String,
) -> Result<Value, String> {
    teamwork::teamwork_upload_file(window, app, state, org_id, path).await
}

#[tauri::command]
pub(crate) async fn teamwork_download_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    file_id: String,
    name: String,
) -> Result<Value, String> {
    teamwork::teamwork_download_file(window, app, state, org_id, file_id, name).await
}

#[tauri::command]
pub(crate) async fn teamwork_delete_file(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
    file_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_delete_file(window, app, state, org_id, file_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_bind_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_bind_storage(window, app, state, org_id).await
}

#[tauri::command]
pub(crate) async fn teamwork_check_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    org_id: String,
) -> Result<Value, String> {
    teamwork::teamwork_check_storage(window, app, state, org_id).await
}
