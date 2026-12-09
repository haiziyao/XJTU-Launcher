//! Tauri commands for the shared study library plugin.

use crate::features::library::{self, Facets, FileLink, Overview, SavedFile, SearchPage};
use tauri::{AppHandle, WebviewWindow};

#[tauri::command]
pub(crate) fn library_overview(window: WebviewWindow, app: AppHandle) -> Result<Overview, String> {
    library::library_overview(window, app)
}

#[tauri::command]
pub(crate) fn library_facets(window: WebviewWindow, app: AppHandle) -> Result<Facets, String> {
    library::library_facets(window, app)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) fn library_search(
    window: WebviewWindow,
    app: AppHandle,
    query: String,
    source: Option<String>,
    folder: Option<String>,
    ext: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<SearchPage, String> {
    library::library_search(window, app, query, source, folder, ext, offset, limit)
}

#[tauri::command]
pub(crate) async fn library_refresh(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Overview, String> {
    library::library_refresh(window, app).await
}

#[tauri::command]
pub(crate) async fn library_file_url(
    window: WebviewWindow,
    app: AppHandle,
    entry_id: String,
) -> Result<FileLink, String> {
    library::library_file_url(window, app, entry_id).await
}

#[tauri::command]
pub(crate) async fn library_save_file(
    window: WebviewWindow,
    app: AppHandle,
    entry_id: String,
) -> Result<SavedFile, String> {
    library::library_save_file(window, app, entry_id).await
}
