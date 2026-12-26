//! Undergraduate and graduate (GSTE) course evaluation commands.

use super::{require_school_feature, save_school_session, school_account, should_renew_read};
use crate::commands::session;
use crate::*;
use tauri::{Emitter, Manager, WebviewWindow};

async fn save_gste_session(
    _app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    account_id: &str,
    generation: u64,
    cookies: String,
) -> Result<(), String> {
    state
        .login()
        .set_site(
            account_id,
            generation,
            "gste",
            accounts::SiteSession {
                cookies: Some(cookies),
                token: None,
                system_type: None,
            },
            None,
        )
        .await
}

#[tauri::command]
pub(crate) async fn school_gste_list(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<school::gste::Assessment>, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let service = session::Service::Gste;
    let seen = Some(state.login().revision(service.key()));
    let (account, _) = school_account(&app, &state).await?;
    let mut outcome = school::gste::list(account.clone()).await;
    if outcome
        .as_ref()
        .err()
        .is_some_and(|error| should_renew_read(service, false, error))
    {
        // Reads may renew once; a second failure is reported as-is.
        session::renew(&app, &state, service, seen).await?;
        let next = state.login().snapshot().await?;
        if next.account.id != account.id {
            return Err("校园账号已切换，请重新查询".into());
        }
        outcome = school::gste::list(next.account).await;
    }
    outcome.map_err(|error| {
        if session::is_login_error(service, &error) {
            "研究生评教会话已失效且自动续期失败，请稍后重试或在账号设置重新登录校园账号".to_string()
        } else {
            error
        }
    })
}

#[tauri::command]
pub(crate) async fn school_gste_preview(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    params: school::gste::Params,
) -> Result<school::gste::Preview, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state.gste.preview(account, generation, params).await?;
    save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(preview)
}

#[tauri::command]
pub(crate) async fn school_gste_submit(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    preview: school::gste::Submission,
    confirm: bool,
) -> Result<school::gste::Outcome, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (outcome, cookies) = state
        .gste
        .submit(account, generation, preview, confirm)
        .await?;
    if let Some(cookies) = cookies {
        save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    }
    Ok(outcome)
}

#[tauri::command]
pub(crate) fn school_gste_cancel(
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    preview_id: String,
) -> Result<(), String> {
    crate::main_only(&window)?;
    state.gste.cancel(&preview_id)
}

#[tauri::command]
pub(crate) async fn school_gste_login(
    window: WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<bool, String> {
    crate::main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let visitor = device_visitor(&app, &account.username).await?;
    let cookies = school::gste::login(&account, &visitor).await?;
    save_gste_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(true)
}

/// Build an evaluation preview for the Agent. It queries the school but never
/// submits anything; the returned `id` can be submitted later.
pub(crate) async fn prepare_evaluations(
    app: &tauri::AppHandle,
    request: school::evaluation::Prepare,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "evaluations")?;
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state
        .evaluations
        .prepare(account, generation, request)
        .await?;
    save_school_session(app, &state, &account_id, generation, cookies).await?;
    serde_json::to_value(preview).map_err(|_| "无法序列化评教预览".into())
}

/// Submit a preview that the Agent already showed to the user. The caller must
/// only reach this after an explicit confirmation.
pub(crate) async fn submit_evaluations(
    app: &tauri::AppHandle,
    preview_id: String,
) -> Result<serde_json::Value, String> {
    require_school_feature(app, "evaluations")?;
    let state = app.state::<AppState>();
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(app, &state).await?;
    let account_id = account.id.clone();
    let (outcomes, cookies) = state
        .evaluations
        .submit(&preview_id, account, generation, |_| {})
        .await?;
    // A local save failure must not turn an accepted submission into a retry.
    if let Some(cookies) = cookies {
        let _ = state
            .login()
            .patch_account(&account_id, Some(generation), |account| {
                account.cookies = cookies;
                Ok(())
            })
            .await;
    }
    serde_json::to_value(serde_json::json!({"outcomes": outcomes}))
        .map_err(|_| "无法序列化评教结果".into())
}

#[tauri::command]
pub(crate) async fn school_prepare_evaluations(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    input: school::evaluation::Prepare,
) -> Result<school::evaluation::Preview, String> {
    main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (preview, cookies) = state
        .evaluations
        .prepare(account, generation, input)
        .await?;
    save_school_session(&app, &state, &account_id, generation, cookies).await?;
    Ok(preview)
}

#[tauri::command]
pub(crate) async fn school_submit_evaluations(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    preview_id: String,
) -> Result<Vec<school::evaluation::Outcome>, String> {
    main_only(&window)?;
    require_school_feature(&app, "evaluations")?;
    let _service_guard = state.school_lock.lock().await;
    let (account, generation) = school_account(&app, &state).await?;
    let account_id = account.id.clone();
    let (results, cookies) = state
        .evaluations
        .submit(&preview_id, account, generation, |progress| {
            let _ = window.emit("school-evaluation-progress", progress);
        })
        .await?;
    // A local save failure must not turn already accepted submissions into retryable failures.
    let saved = if let Some(cookies) = cookies {
        state
            .login()
            .patch_account(&account_id, Some(generation), |account| {
                account.cookies = cookies;
                Ok(())
            })
            .await
            .is_ok()
    } else {
        false
    };
    if !saved {
        let _ = window.emit(
            "school-session-save-failed",
            "评教结果已返回，但本地会话保存失败",
        );
    }
    Ok(results)
}

#[tauri::command]
pub(crate) fn school_cancel_evaluations(
    window: WebviewWindow,
    state: tauri::State<AppState>,
    preview_id: String,
) -> Result<(), String> {
    main_only(&window)?;
    state.evaluations.cancel(&preview_id)
}
