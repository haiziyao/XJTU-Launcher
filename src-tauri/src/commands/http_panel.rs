//! Tauri commands for the HTTP debug panel plugin.

use crate::features::http_panel::{
    self, PanelResponse, PanelStatus, RefreshedProfile, RequestInput, State as HttpPanelState,
};
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) async fn http_panel_refresh_profile(
    window: WebviewWindow,
    app: AppHandle,
    app_state: State<'_, crate::AppState>,
) -> Result<RefreshedProfile, String> {
    http_panel::http_panel_refresh_profile(window, app, app_state).await
}

#[tauri::command]
pub(crate) fn http_panel_read_doc(window: WebviewWindow, path: String) -> Result<String, String> {
    http_panel::http_panel_read_doc(window, path)
}

#[tauri::command]
pub(crate) async fn http_panel_status(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, HttpPanelState>,
    app_state: State<'_, crate::AppState>,
) -> Result<PanelStatus, String> {
    http_panel::http_panel_status(window, app, state, app_state).await
}

#[tauri::command]
pub(crate) fn http_panel_clear(
    window: WebviewWindow,
    state: State<'_, HttpPanelState>,
) -> Result<(), String> {
    http_panel::http_panel_clear(window, state)
}

#[tauri::command]
pub(crate) async fn http_panel_request(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, HttpPanelState>,
    app_state: State<'_, crate::AppState>,
    input: RequestInput,
) -> Result<PanelResponse, String> {
    http_panel::http_panel_request(window, app, state, app_state, input).await
}
