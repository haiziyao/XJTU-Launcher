//! Tauri commands for application updates.

use crate::features::updates::{self, State as UpdateState, Status};
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) fn update_status(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, UpdateState>,
) -> Result<Status, String> {
    updates::update_status(app, window, state)
}

#[tauri::command]
pub(crate) async fn check_app_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, UpdateState>,
) -> Result<Status, String> {
    updates::check_app_update(app, window, state).await
}

#[tauri::command]
pub(crate) async fn install_app_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, UpdateState>,
    app_state: State<'_, crate::AppState>,
) -> Result<(), String> {
    updates::install_app_update(app, window, state, app_state).await
}

#[tauri::command]
pub(crate) fn restart_after_update(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, UpdateState>,
    app_state: State<'_, crate::AppState>,
) -> Result<(), String> {
    updates::restart_after_update(app, window, state, app_state)
}
