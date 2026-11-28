//! Tauri commands for the network domain.

use super::accounts::account_changed;
use super::session::{
    refresh_saved_session, renew_direct_session, renew_main_session, NetworkCheck, SessionRefresh,
};
use crate::*;
use tauri::WebviewWindow;

/// Outcome of adapting the saved access route to the network the app is on.
enum Adopted {
    Switched,
    NeedsManual,
}

/// Keeps the saved route in step with the current network. Tried in order:
/// reuse the saved session on the new route (no login), then sign in again
/// with the saved password. Without a password and without a working session,
/// changing `mode` alone would break every campus request, so the caller asks
/// the user to log in again.
async fn adopt_access_mode(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    account: &crate::identity::accounts::Account,
    mode: network::AccessMode,
    generation: u64,
) -> Result<Adopted, String> {
    let session = vault::Session {
        degree: account.degree.clone(),
        token: account.token.clone(),
        mode,
        cookies: Some(account.cookies.clone()),
    };
    if campus::session_valid(&session).await {
        let patched = state
            .login()
            .patch_account(&account.id, Some(generation), |account| {
                account.mode = mode;
                Ok(())
            })
            .await;
        if let Err(error) = patched {
            // A main-session renewal can finish while the route is being
            // tested; it bumps the generation but keeps the same account and
            // already probed the network itself. Accept it when the stored
            // route now matches; otherwise the change is real, so report it.
            let snapshot = state.login().snapshot().await?;
            if snapshot.account.id == account.id && snapshot.account.mode == mode {
                return Ok(Adopted::Switched);
            }
            return Err(error);
        }
        return Ok(Adopted::Switched);
    }
    if account.password.is_none() {
        return Ok(Adopted::NeedsManual);
    }
    match renew_main_session(app, state, None, true, false).await? {
        SessionRefresh::Refreshed => Ok(Adopted::Switched),
        SessionRefresh::NeedsManual => Ok(Adopted::NeedsManual),
    }
}

#[tauri::command]
pub(crate) async fn check_network(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
) -> Result<NetworkCheck, String> {
    main_only(&window)?;
    let generation = state.login().generation();
    let path = accounts_path(&app)?;
    let (mut session, mut account) = match state.login().snapshot().await {
        Ok(snapshot) => {
            let account = snapshot.account;
            (
                Some(vault::Session {
                    degree: account.degree.clone(),
                    token: account.token.clone(),
                    mode: account.mode,
                    cookies: Some(account.cookies.clone()),
                }),
                Some(account),
            )
        }
        // A machine that never bound an account can still use the legacy
        // device session saved in the vault.
        Err(_) if !path.exists() => (vault::session()?, None),
        Err(_) => (None, None),
    };
    let Some(active) = session.as_ref() else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "未绑定校园账号，无法检测校园网络".into(),
            direct_session: false,
        });
    };
    let mut direct_session = account
        .as_ref()
        .is_some_and(|account| account.direct_cookies.is_some());
    let direct = campus::reachable(active, network::AccessMode::Direct).await;
    let vpn = !direct && campus::reachable(active, network::AccessMode::Webvpn).await;
    if generation != state.login().generation() {
        return Err("账户状态已变化，请重新检查".into());
    }
    let desired = if direct {
        network::AccessMode::Direct
    } else if vpn {
        network::AccessMode::Webvpn
    } else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "校园网和 vpn 均不可用".into(),
            direct_session,
        });
    };
    // The saved route can outlive the network it was chosen on: a WebVPN
    // account stays on WebVPN after the machine joins the campus network, and
    // a direct account fails once it leaves. Adopt the route that works now
    // instead of waiting for every service session to expire.
    let mut switched = false;
    if let Some(current) = account.as_ref() {
        if current.mode != desired {
            match adopt_access_mode(&app, &state, current, desired, generation).await? {
                Adopted::Switched => {
                    if let Ok(snapshot) = state.login().snapshot().await {
                        switched = snapshot.account.mode == desired;
                        direct_session = snapshot.account.direct_cookies.is_some();
                        session = Some(vault::Session {
                            degree: snapshot.account.degree.clone(),
                            token: snapshot.account.token.clone(),
                            mode: snapshot.account.mode,
                            cookies: Some(snapshot.account.cookies.clone()),
                        });
                        account = Some(snapshot.account);
                    }
                    if switched {
                        account_changed(
                            &app,
                            if direct {
                                "已切换到校园网直连"
                            } else {
                                "已切换到 VPN"
                            },
                        );
                    }
                }
                Adopted::NeedsManual => {
                    return Ok(NetworkCheck {
                        tone: "manual",
                        message: "网络环境已变化，请重新登录校园账号".into(),
                        direct_session,
                    });
                }
            }
        }
    }
    let Some(active) = session.as_ref() else {
        return Ok(NetworkCheck {
            tone: "neutral",
            message: "未绑定校园账号，无法检测校园网络".into(),
            direct_session,
        });
    };
    let (tone, mut message) = if direct {
        (
            "campus",
            if switched {
                "校园网环境下，已切换到直连".to_string()
            } else {
                "校园网环境下，网络可正常访问".to_string()
            },
        )
    } else {
        (
            "vpn",
            if switched {
                "检测到非校园网环境，已切换到 vpn".to_string()
            } else {
                "检测到非校园网环境，目前自动连接vpn".to_string()
            },
        )
    };
    // A bound account can outlive its VPN session; refresh it on the spot when
    // the saved password allows an unattended login. A session that cannot be
    // renewed turns the whole result red.
    let academic_ok = match &account {
        Some(account) => school::academic_available(account).await,
        None => true,
    };
    if !campus::session_valid(active).await || !academic_ok {
        match refresh_saved_session(&app, &state).await {
            Ok(SessionRefresh::Refreshed) => message.push_str("，校园会话已刷新"),
            Ok(SessionRefresh::NeedsManual) => {
                return Ok(NetworkCheck {
                    tone: "manual",
                    message: "校园会话已失效，请手动重新登录".into(),
                    direct_session,
                })
            }
            Err(error) => {
                return Ok(NetworkCheck {
                    tone: "manual",
                    message: format!("自动登录失败：{error}，请手动重新登录"),
                    direct_session,
                })
            }
        }
    }
    // Direct-only tools (card, fitness) need their own CAS session. Prepare it
    // here so opening one does not have to wait; failures leave the existing
    // "VPN 下不可用" label untouched.
    if let Some(account) = &account {
        if account.mode == network::AccessMode::Webvpn
            && account.direct_cookies.is_none()
            && account.password.is_some()
            && renew_direct_session(&app, &state, None, false)
                .await
                .is_ok()
        {
            direct_session = true;
        }
    }
    Ok(NetworkCheck {
        tone,
        message,
        direct_session,
    })
}
/// Public notice boards shown on the home page. No account or cookies are
/// involved; the closed channel list lives in `school::notices`.
#[tauri::command]
pub(crate) async fn campus_notices(
    window: WebviewWindow,
    channel: String,
    limit: u32,
) -> Result<serde_json::Value, String> {
    main_only(&window)?;
    school::notices::list(&channel, limit).await
}

#[tauri::command]
pub(crate) async fn open_external(
    app: tauri::AppHandle,
    window: WebviewWindow,
    state: tauri::State<'_, AppState>,
    url: String,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    main_only(&window)?;
    let url = plugins::validate_url(&url)?;
    if !network::campus_web_url(&url) {
        return app
            .opener()
            .open_url(url.as_str(), None::<&str>)
            .map_err(|_| "无法打开系统浏览器".into());
    }
    open_campus_url(&app, &state, url).await
}

/// Opens a school URL in the native campus window with the active account.
pub(crate) async fn open_campus_url(
    app: &tauri::AppHandle,
    state: &tauri::State<'_, AppState>,
    url: url::Url,
) -> Result<(), String> {
    let snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| "请先添加并登录校园账号".to_string())?;
    let account = snapshot.account;
    let session = campus_browser::Session {
        account_id: account.id.clone(),
        generation: snapshot.generation,
        display_name: account
            .name
            .clone()
            .unwrap_or_else(|| account.username.clone()),
        mode: account.mode,
        cookies: account.cookies.clone(),
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        campus_browser::open(&app, session, url).map(|_| ())
    })
    .await
    .map_err(|_| "校园窗口初始化失败")?
}
