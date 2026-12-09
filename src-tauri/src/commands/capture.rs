//! Tauri commands for the replay slide capture plugin.

use crate::plugins::capture::{self, CaptureImage, CaptureOrder, CapturePage, CaptureSession};
use tauri::{AppHandle, WebviewWindow};

#[tauri::command]
pub(crate) fn capture_session_load(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
) -> Result<Option<CaptureSession>, String> {
    capture::capture_session_load(app, window, activity)
}

#[tauri::command]
pub(crate) fn capture_session_save(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
    session: serde_json::Value,
) -> Result<(), String> {
    capture::capture_session_save(app, window, activity, session)
}

#[tauri::command]
pub(crate) fn capture_page_add(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
    page: CapturePage,
    data: String,
) -> Result<CapturePage, String> {
    capture::capture_page_add(app, window, activity, page, data)
}

#[tauri::command]
pub(crate) fn capture_pages_read(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
    ids: Vec<u64>,
) -> Result<Vec<CaptureImage>, String> {
    capture::capture_pages_read(app, window, activity, ids)
}

#[tauri::command]
pub(crate) fn capture_pages_delete(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
    ids: Vec<u64>,
) -> Result<(), String> {
    capture::capture_pages_delete(app, window, activity, ids)
}

#[tauri::command]
pub(crate) fn capture_pages_order(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
    orders: Vec<CaptureOrder>,
) -> Result<(), String> {
    capture::capture_pages_order(app, window, activity, orders)
}

#[tauri::command]
pub(crate) fn capture_session_clear(
    app: AppHandle,
    window: WebviewWindow,
    activity: u64,
) -> Result<(), String> {
    capture::capture_session_clear(app, window, activity)
}
