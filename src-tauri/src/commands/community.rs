//! Tauri commands for the community hub (auth, content pack, forum, resource sites, search).

use crate::features::community::{auth, forum, pack, resources, search};
use serde_json::Value;
use tauri::{AppHandle, State, WebviewWindow};

#[tauri::command]
pub(crate) async fn agent_search_status(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    probe: Option<bool>,
) -> Result<search::SearchStatus, String> {
    search::agent_search_status(app, window, state, probe).await
}

#[tauri::command]
pub(crate) async fn community_agent_search(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    query: String,
) -> Result<search::SearchAnswer, String> {
    search::community_agent_search(app, window, state, query).await
}

#[tauri::command]
pub(crate) async fn community_auth_status(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
) -> Result<auth::CommunityAuth, String> {
    auth::community_auth_status(app, window, state).await
}

#[tauri::command]
pub(crate) async fn community_login(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    privacy_accepted: Option<bool>,
) -> Result<auth::CommunityAuth, String> {
    auth::community_login(app, window, state, privacy_accepted).await
}

#[tauri::command]
pub(crate) async fn community_register(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
    nickname: Option<String>,
    privacy_accepted: bool,
) -> Result<auth::CommunityAuth, String> {
    auth::community_register(app, window, state, nickname, privacy_accepted).await
}

#[tauri::command]
pub(crate) async fn community_logout(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
) -> Result<(), String> {
    auth::community_logout(window, state).await
}

#[tauri::command]
pub(crate) fn community_pack(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<pack::PackResponse, String> {
    pack::community_pack(window, app)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub(crate) async fn forum_posts(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    category: Option<String>,
    tag: Option<String>,
    q: Option<String>,
    sort: Option<String>,
    mode: Option<String>,
    limit: Option<u32>,
    offset: Option<u32>,
) -> Result<Value, String> {
    forum::forum_posts(
        window, app, state, category, tag, q, sort, mode, limit, offset,
    )
    .await
}

#[tauri::command]
pub(crate) async fn forum_post(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    id: String,
) -> Result<Value, String> {
    forum::forum_post(window, app, state, id).await
}

#[tauri::command]
pub(crate) async fn forum_meta(
    window: WebviewWindow,
    app: AppHandle,
    state: State<'_, crate::AppState>,
    category: Option<String>,
) -> Result<Value, String> {
    forum::forum_meta(window, app, state, category).await
}

#[tauri::command]
pub(crate) fn resource_sites(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<resources::ResourceCatalog, String> {
    resources::resource_sites(window, app)
}
