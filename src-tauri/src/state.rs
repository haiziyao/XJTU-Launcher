//! Shared application state and helpers used by every Tauri command module.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use tauri::WebviewWindow;

#[derive(Default)]
pub(crate) struct AppState {
    pub(crate) config_lock: Mutex<()>,
    pub(crate) providers_lock: Mutex<()>,
    pub(crate) mcp_lock: Mutex<()>,
    /// Loaded once in `setup`; every campus read goes through it.
    pub(crate) auth_context: OnceLock<Arc<crate::context::LoginContext>>,
    pub(crate) auth: crate::auth::Manager,
    pub(crate) school_lock: tokio::sync::Mutex<()>,
    pub(crate) evaluations: crate::school::evaluation::Manager,
    pub(crate) gste: crate::school::gste::Manager,
    pub(crate) agent: crate::agent::Manager,
    /// Serializes timetable customization reads and writes.
    pub(crate) timetable_lock: Mutex<()>,
    /// Serializes writes to the local file library's index. Importing hashes
    /// and copies outside this lock; only the commit needs it.
    pub(crate) library_lock: std::sync::Arc<std::sync::Mutex<()>>,
    /// One migration at a time; a second run would copy half-moved data.
    pub(crate) storage_lock: tokio::sync::Mutex<()>,
    /// App-only font files, downloads and their index.
    pub(crate) fonts: crate::fonts::Manager,
}

impl AppState {
    pub(crate) fn login(&self) -> &crate::context::LoginContext {
        self.auth_context
            .get()
            .expect("login context initialized in setup")
            .as_ref()
    }
}

pub(crate) fn accounts_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    crate::storage::path(app, "state/campus-accounts.enc")
}

/// Match the platform inputs of xjtu-login-core 0.1.1. Only the derived ID
/// leaves the app. CAS begins before the user supplies their username.
pub(crate) async fn device_name(_app: &tauri::AppHandle) -> Result<String, String> {
    #[cfg(target_os = "macos")]
    let value = tokio::process::Command::new("/usr/sbin/scutil")
        .args(["--get", "LocalHostName"])
        .output()
        .await
        .ok()
        .filter(|v| v.status.success())
        .and_then(|v| String::from_utf8(v.stdout).ok());
    #[cfg(target_os = "linux")]
    let value = tokio::fs::read_to_string("/proc/sys/kernel/hostname")
        .await
        .ok();
    #[cfg(windows)]
    let value = std::env::var("COMPUTERNAME").ok();
    #[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
    let value: Option<String> = None;
    value.ok_or_else(|| "无法读取本机设备名，无法生成校园登录设备标识".into())
}

pub(crate) async fn device_visitor(
    app: &tauri::AppHandle,
    username: &str,
) -> Result<String, String> {
    xjtu_login_core::derive_visitor_id(username, &device_name(app).await?)
        .map_err(|e| e.to_string())
}

pub(crate) fn main_only(window: &WebviewWindow) -> Result<(), String> {
    if window.label() == "main" {
        Ok(())
    } else {
        Err("此窗口不能访问启动器能力".into())
    }
}

pub(crate) fn config_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    crate::storage::config_path(app)
}
