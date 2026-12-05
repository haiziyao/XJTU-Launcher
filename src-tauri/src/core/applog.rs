//! 极简文件日志：Tauri 应用从 Finder 启动时没有终端，stderr 会丢失。
//!
//! 所有诊断信息写到 `~/.xjtu-launcher/logs/app.log`，超过 2 MB 轮转一次。
//! 只记诊断信息，不记 cookie、token 或学号。

use std::io::Write;
use tauri::AppHandle;

/// 追加一行日志。任何失败都静默忽略，日志本身不能影响功能。
pub fn write(app: &AppHandle, module: &str, message: &str) {
    let Ok(root) = crate::storage::root(app) else {
        return;
    };
    let dir = root.join("logs");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let path = dir.join("app.log");
    if let Ok(meta) = std::fs::metadata(&path) {
        if meta.len() > 2 * 1024 * 1024 {
            let _ = std::fs::rename(&path, dir.join("app.log.1"));
        }
    }
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or(0);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "[{seconds}] [{module}] {message}");
    }
}
