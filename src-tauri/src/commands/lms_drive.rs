//! Tauri commands for the 思源网盘 plugin and its local WebDAV gateway.

use crate::features::lms_drive::{
    self, webdav, DriveFileInfo, DriveListQuery, DrivePage, DriveUpload,
};
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) async fn lms_drive_list(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    query: DriveListQuery,
) -> Result<DrivePage, String> {
    lms_drive::lms_drive_list(window, app, state, query).await
}

#[tauri::command]
pub(crate) async fn lms_drive_storage(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    lms_drive::lms_drive_storage(window, app, state).await
}

#[tauri::command]
pub(crate) async fn lms_drive_limits(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
) -> Result<Value, String> {
    lms_drive::lms_drive_limits(window, app, state).await
}

#[tauri::command]
pub(crate) async fn lms_drive_create_folder(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    name: String,
) -> Result<Value, String> {
    lms_drive::lms_drive_create_folder(window, app, state, parent_id, name).await
}

#[tauri::command]
pub(crate) async fn lms_drive_probe(
    window: WebviewWindow,
    app: AppHandle,
    path: String,
) -> Result<DriveFileInfo, String> {
    lms_drive::lms_drive_probe(window, app, path).await
}

#[tauri::command]
pub(crate) async fn lms_drive_upload_data(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    name: String,
    data_base64: String,
) -> Result<DriveUpload, String> {
    lms_drive::lms_drive_upload_data(window, app, state, parent_id, name, data_base64).await
}

#[tauri::command]
pub(crate) async fn lms_drive_upload(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    parent_id: Option<u64>,
    path: String,
) -> Result<DriveUpload, String> {
    lms_drive::lms_drive_upload(window, app, state, parent_id, path).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn lms_drive_download(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    name: String,
    chunked: Option<bool>,
    parent_id: Option<u64>,
) -> Result<Value, String> {
    lms_drive::lms_drive_download(window, app, state, upload_id, name, chunked, parent_id).await
}

#[tauri::command]
pub(crate) async fn lms_drive_rename(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    name: String,
    chunked: Option<bool>,
) -> Result<Value, String> {
    lms_drive::lms_drive_rename(window, app, state, upload_id, name, chunked).await
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn lms_drive_delete(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
    chunked: Option<bool>,
    parent_id: Option<u64>,
    name: Option<String>,
) -> Result<Value, String> {
    lms_drive::lms_drive_delete(window, app, state, upload_id, chunked, parent_id, name).await
}

#[tauri::command]
pub(crate) async fn lms_drive_references(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    upload_id: u64,
) -> Result<Value, String> {
    lms_drive::lms_drive_references(window, app, state, upload_id).await
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_status(
    window: WebviewWindow,
) -> Result<webdav::Status, String> {
    webdav::lms_drive_webdav_status(window).await
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_start(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<webdav::Status, String> {
    webdav::lms_drive_webdav_start(window, app).await
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_stop(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<webdav::Status, String> {
    webdav::lms_drive_webdav_stop(window, app).await
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_mount(window: WebviewWindow) -> Result<Value, String> {
    webdav::lms_drive_webdav_mount(window).await
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_refresh(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Value, String> {
    webdav::lms_drive_webdav_refresh(window, app).await
}
