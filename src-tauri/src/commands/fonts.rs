//! Tauri commands for the font library plugin.

use crate::features::fonts::{self, InstalledFont, LibraryState};
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) fn fonts_state(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
) -> Result<LibraryState, String> {
    fonts::fonts_state(app, window, state)
}

#[tauri::command]
pub(crate) async fn font_download(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<InstalledFont, String> {
    fonts::font_download(app, window, state, id).await
}

#[tauri::command]
pub(crate) fn font_download_cancel(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<bool, String> {
    fonts::font_download_cancel(window, state, id)
}

#[tauri::command]
pub(crate) async fn font_remove(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<(), String> {
    fonts::font_remove(app, window, state, id).await
}

#[tauri::command]
pub(crate) async fn font_data(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<tauri::ipc::Response, String> {
    fonts::font_data(app, window, state, id).await
}

#[tauri::command]
pub(crate) async fn font_add_local(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    path: String,
) -> Result<InstalledFont, String> {
    fonts::font_add_local(app, window, state, path).await
}
