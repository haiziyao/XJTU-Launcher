//! Tauri commands for the minimized desktop pet window.

use crate::features::pet_desktop::{self, View};
use tauri::{AppHandle, WebviewWindow};

#[tauri::command]
pub(crate) fn pet_view(app: AppHandle, window: WebviewWindow) -> Result<View, String> {
    pet_desktop::pet_view(app, window)
}

#[tauri::command]
pub(crate) fn pet_restore(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    pet_desktop::pet_restore(app, window)
}

#[tauri::command]
pub(crate) fn pet_open_settings(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    pet_desktop::pet_open_settings(app, window)
}

#[tauri::command]
pub(crate) fn pet_set_bar_hidden(
    app: AppHandle,
    window: WebviewWindow,
    hidden: bool,
) -> Result<View, String> {
    pet_desktop::pet_set_bar_hidden(app, window, hidden)
}

#[tauri::command]
pub(crate) fn pet_push_notification(
    app: AppHandle,
    window: WebviewWindow,
    source: String,
    text: String,
    key: Option<String>,
) -> Result<(), String> {
    pet_desktop::pet_push_notification(app, window, source, text, key)
}

#[tauri::command]
pub(crate) fn pet_preview(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    pet_desktop::pet_preview(app, window)
}
