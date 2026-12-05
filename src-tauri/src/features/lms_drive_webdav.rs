//! 思源网盘的本地 WebDAV 网关。
//!
//! Finder 挂载 `http://127.0.0.1:<port>/` 后，所有请求都在本层翻译成思源接口：
//! PROPFIND 读本地虚拟目录索引，GET 走 `/api/uploads/{id}/blob`，PUT 收完整
//! 流后走整文件或分片上传，MKCOL / DELETE / MOVE 改索引并尽可能同步远端。
//!
//! 目录树由 [`super::lms_drive_vfs`] 维护：跨文件夹移动只改本地父子关系，
//! 不碰远端文件位置，所以 Finder 里可以自由整理，而思源那边不会收到不存在的
//! MOVE 请求。

use super::lms_drive::{
    chunk_manifest_by_id, chunk_payload_range, chunk_plan, content_type, json_u64, remote_children,
    run_with_context_fast, SMALL_UPLOAD_LIMIT,
};
use super::lms_drive_vfs::{self, Vfs, VfsNode, ROOT};
use bytes::Bytes;
use chrono::{DateTime, Utc};
use http_body::{Body as HttpBody, Frame};
use http_body_util::combinators::BoxBody;
use http_body_util::{BodyExt, Full};
use hyper::{body::Incoming, header, service::service_fn, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::net::TcpListener;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex, OnceLock};
use std::task::{Context as TaskContext, Poll};
use std::time::Duration;
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener as AsyncListener;
use tokio::sync::{mpsc, oneshot, Mutex as AsyncMutex};
use xjtu_login_core::large;

const DEFAULT_PORT: u16 = 52147;
const USERNAME: &str = "xjtu";
/// Buffered GET is capped so a large single file cannot exhaust memory.
const MAX_DOWNLOAD: u64 = 512 * 1024 * 1024;
/// Chunked files are streamed part by part, so they can use the full 2 GB
/// upload ceiling without buffering the whole file.
const MAX_CHUNKED_DOWNLOAD: u64 = 2 * 1024 * 1024 * 1024;
const REFRESH_INTERVAL: Duration = Duration::from_secs(300);
const BODY_LIMIT_HINT: &str = "文件没有传完或读取失败";

type Reply = Response<BoxBody<Bytes, std::io::Error>>;

fn full(bytes: impl Into<Bytes>) -> BoxBody<Bytes, std::io::Error> {
    Full::new(bytes.into())
        .map_err(|never: std::convert::Infallible| match never {})
        .boxed()
}

/// Streams a chunked download from an mpsc channel. The producer downloads one
/// 256 MB part at a time; backpressure keeps at most one part in memory.
struct ChannelBody {
    receiver: mpsc::Receiver<Result<Bytes, std::io::Error>>,
}

impl HttpBody for ChannelBody {
    type Data = Bytes;
    type Error = std::io::Error;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut TaskContext<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        match self.get_mut().receiver.poll_recv(cx) {
            Poll::Ready(Some(Ok(bytes))) => Poll::Ready(Some(Ok(Frame::data(bytes)))),
            Poll::Ready(Some(Err(error))) => Poll::Ready(Some(Err(error))),
            Poll::Ready(None) => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

fn chunk_error(message: impl Into<String>) -> std::io::Error {
    std::io::Error::other(message.into())
}

// ---------------------------------------------------------------------------
// Settings
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    enabled: bool,
    port: u16,
    /// Basic Auth password. A local-only random token, not an account secret.
    token: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: false,
            port: DEFAULT_PORT,
            token: uuid::Uuid::new_v4().simple().to_string(),
        }
    }
}

fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::storage::home(app)?.join("lms-drive-webdav.json"))
}

fn load_config(app: &AppHandle) -> Result<Config, String> {
    let path = config_path(app)?;
    match std::fs::read(&path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
        Err(_) => {
            let config = Config::default();
            save_config(app, &config)?;
            Ok(config)
        }
    }
}

fn save_config(app: &AppHandle, config: &Config) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(config).map_err(|_| "无法保存 WebDAV 配置")?;
    crate::config::write_atomic(&config_path(app)?, &bytes)
}

fn vfs_path(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(crate::storage::home(app)?.join("lms-drive-vfs.json"))
}

// ---------------------------------------------------------------------------
// Server state
// ---------------------------------------------------------------------------

struct Running {
    port: u16,
    shutdown: Option<oneshot::Sender<()>>,
}

struct Server {
    running: Mutex<Option<Running>>,
    error: Mutex<Option<String>>,
    config: Mutex<Config>,
    vfs: Mutex<Vfs>,
    last_refresh: Mutex<Option<String>>,
    refreshing: Mutex<bool>,
    refresh_loop: Mutex<bool>,
    /// Serialises writes (PUT/MKCOL/DELETE/MOVE) and refreshes. Reads only take
    /// the VFS mutex for a moment, so PROPFIND is never blocked by an upload.
    write_lock: AsyncMutex<()>,
}

static SERVER: OnceLock<Arc<Server>> = OnceLock::new();

fn server() -> &'static Arc<Server> {
    SERVER.get_or_init(|| {
        Arc::new(Server {
            running: Mutex::new(None),
            error: Mutex::new(None),
            config: Mutex::new(Config::default()),
            vfs: Mutex::new(Vfs::new(String::new())),
            last_refresh: Mutex::new(None),
            refreshing: Mutex::new(false),
            refresh_loop: Mutex::new(false),
            write_lock: AsyncMutex::new(()),
        })
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Status {
    pub running: bool,
    pub enabled: bool,
    pub port: u16,
    pub address: String,
    pub username: String,
    pub error: Option<String>,
    pub node_count: usize,
    pub last_refresh: Option<String>,
}

pub(crate) fn status_snapshot() -> Status {
    status()
}

fn status() -> Status {
    let running = server()
        .running
        .lock()
        .ok()
        .and_then(|state| state.as_ref().map(|running| running.port));
    let config = server()
        .config
        .lock()
        .map(|c| c.clone())
        .unwrap_or_default();
    let error = server().error.lock().ok().and_then(|error| error.clone());
    let node_count = server()
        .vfs
        .lock()
        .map(|vfs| vfs.nodes.len())
        .unwrap_or_default();
    let last_refresh = server().last_refresh.lock().ok().and_then(|at| at.clone());
    Status {
        running: running.is_some(),
        enabled: config.enabled,
        port: running.unwrap_or(config.port),
        address: format!("http://127.0.0.1:{}/", running.unwrap_or(config.port)),
        username: USERNAME.into(),
        error,
        node_count,
        last_refresh,
    }
}

fn set_error(message: Option<String>) {
    if let Ok(mut error) = server().error.lock() {
        *error = message;
    }
}

// ---------------------------------------------------------------------------
// Lifecycle
// ---------------------------------------------------------------------------

fn bind(preferred: u16) -> Result<(TcpListener, u16), String> {
    if let Ok(listener) = TcpListener::bind(("127.0.0.1", preferred)) {
        return Ok((listener, preferred));
    }
    TcpListener::bind(("127.0.0.1", 0))
        .and_then(|listener| listener.local_addr().map(|addr| (listener, addr.port())))
        .map_err(|error| format!("无法监听本机端口：{error}"))
}

fn start_server(app: &AppHandle, preferred: u16) -> Result<u16, String> {
    let mut running = server().running.lock().map_err(|_| "WebDAV 状态不可用")?;
    if let Some(current) = running.as_ref() {
        return Ok(current.port);
    }
    let (listener, port) = match bind(preferred) {
        Ok(bound) => bound,
        Err(message) => {
            set_error(Some(message.clone()));
            return Err(message);
        }
    };
    listener
        .set_nonblocking(true)
        .map_err(|error| format!("无法启动 WebDAV：{error}"))?;
    let (shutdown, mut stop) = oneshot::channel();
    let serve_app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Ok(listener) = AsyncListener::from_std(listener) else {
            return;
        };
        loop {
            tokio::select! {
                _ = &mut stop => break,
                accepted = listener.accept() => {
                    let Ok((stream, _)) = accepted else { continue };
                    let app = serve_app.clone();
                    tauri::async_runtime::spawn(async move {
                        let service = service_fn(move |request: Request<Incoming>| {
                            let app = app.clone();
                            async move {
                                Ok::<_, std::convert::Infallible>(handle(app, request).await)
                            }
                        });
                        let _ = hyper::server::conn::http1::Builder::new()
                            .serve_connection(TokioIo::new(stream), service)
                            .await;
                    });
                }
            }
        }
    });
    *running = Some(Running {
        port,
        shutdown: Some(shutdown),
    });
    set_error(None);
    spawn_refresh_loop(app.clone());
    Ok(port)
}

fn stop_server() {
    if let Ok(mut running) = server().running.lock() {
        if let Some(mut current) = running.take() {
            if let Some(shutdown) = current.shutdown.take() {
                let _ = shutdown.send(());
            }
        }
    }
    set_error(None);
}

/// Load settings and the on-disk index; start listening when the user left the
/// gateway enabled in a previous session.
pub(crate) fn init(app: &AppHandle) {
    let Ok(mut config) = load_config(app) else {
        return;
    };
    // A plugin the user disabled must not keep a loopback port open.
    let plugin_disabled = crate::config_path(app)
        .and_then(|path| crate::config::load(&path))
        .map(|config| {
            config
                .disabled_plugins
                .iter()
                .any(|id| id == crate::plugins::LMS_DRIVE_ID)
        })
        .unwrap_or(false);
    if plugin_disabled && config.enabled {
        config.enabled = false;
        let _ = save_config(app, &config);
    }
    if let Ok(mut saved) = server().config.lock() {
        *saved = config.clone();
    }
    if let Ok(text) = vfs_path(app)
        .and_then(|path| std::fs::read_to_string(&path).map_err(|_| "无法读取网盘索引".to_string()))
    {
        if let Ok(vfs) = serde_json::from_str::<Vfs>(&text) {
            if let Ok(mut slot) = server().vfs.lock() {
                *slot = vfs;
            }
        }
    }
    if config.enabled {
        let _ = start_server(app, config.port);
        spawn_refresh(app.clone());
    }
}

fn spawn_refresh_loop(app: AppHandle) {
    {
        let Ok(mut started) = server().refresh_loop.lock() else {
            return;
        };
        if *started {
            return;
        }
        *started = true;
    }
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(REFRESH_INTERVAL).await;
            if server()
                .running
                .lock()
                .map(|state| state.is_none())
                .unwrap_or(true)
            {
                break;
            }
            if server()
                .refreshing
                .lock()
                .map(|busy| *busy)
                .unwrap_or(false)
            {
                continue;
            }
            let app = app.clone();
            spawn_refresh(app);
        }
        if let Ok(mut started) = server().refresh_loop.lock() {
            *started = false;
        }
    });
}

fn spawn_refresh(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let _ = refresh_now(&app).await;
    });
}

// ---------------------------------------------------------------------------
// Virtual index refresh
// ---------------------------------------------------------------------------

async fn refresh_now(app: &AppHandle) -> Result<(usize, usize), String> {
    {
        let mut busy = server().refreshing.lock().map_err(|_| "刷新状态不可用")?;
        if *busy {
            return Err("正在刷新网盘索引".into());
        }
        *busy = true;
    }
    let result = refresh_inner(app).await;
    if let Ok(mut busy) = server().refreshing.lock() {
        *busy = false;
    }
    match &result {
        Ok((added, removed)) => {
            set_error(None);
            if let Ok(mut at) = server().last_refresh.lock() {
                *at = Some(Utc::now().to_rfc3339());
            }
            crate::core::applog::write(
                app,
                "lms-drive-webdav",
                &format!("索引刷新完成：新增 {added}，移除 {removed}"),
            );
        }
        Err(message) => {
            set_error(Some(message.clone()));
            crate::core::applog::write(
                app,
                "lms-drive-webdav",
                &format!("索引刷新失败：{message}"),
            );
        }
    }
    result
}

async fn refresh_inner(app: &AppHandle) -> Result<(usize, usize), String> {
    let state = app.state::<crate::AppState>();
    let snapshot = state
        .login()
        .snapshot()
        .await
        .map_err(|_| "请先在校园服务里登录思源学堂".to_string())?;
    let account = snapshot
        .account
        .student_id
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| snapshot.account.username.clone());

    // 完整验证一次（每个站点一次轻量请求），确定哪条路由真的可用；之后
    // WebDAV 的普通请求都按这条路由快速建上下文。
    let remote = super::lms_drive::run_with_context(app, &state, |ctx| async move {
        super::lms_drive::set_preferred_mode(ctx.mode());
        let api = ctx.api();
        lms_drive_vfs::scan(&api.lms(), 0).await
    })
    .await?;

    let _guard = server().write_lock.lock().await;
    let mut vfs = server().vfs.lock().map_err(|_| "网盘索引不可用")?;
    if vfs.account != account {
        *vfs = Vfs::new(account);
    }
    let stats = vfs.merge(&remote);
    vfs.updated_at = Some(Utc::now().to_rfc3339());
    persist(app, &vfs)?;
    Ok(stats)
}

fn persist(app: &AppHandle, vfs: &Vfs) -> Result<(), String> {
    let bytes = serde_json::to_vec(vfs).map_err(|_| "无法编码网盘索引")?;
    crate::config::write_atomic(&vfs_path(app)?, &bytes)
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub(crate) async fn lms_drive_webdav_status(window: WebviewWindow) -> Result<Status, String> {
    crate::main_only(&window)?;
    Ok(status())
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_start(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Status, String> {
    crate::main_only(&window)?;
    super::lms_drive::ensure_enabled(&app)?;
    let mut config = load_config(&app)?;
    config.enabled = true;
    save_config(&app, &config)?;
    if let Ok(mut saved) = server().config.lock() {
        *saved = config.clone();
    }
    start_server(&app, config.port)?;
    spawn_refresh(app.clone());
    Ok(status())
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_stop(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Status, String> {
    crate::main_only(&window)?;
    let mut config = load_config(&app)?;
    config.enabled = false;
    save_config(&app, &config)?;
    if let Ok(mut saved) = server().config.lock() {
        *saved = config;
    }
    stop_server();
    Ok(status())
}

/// The URL embeds credentials so Finder can mount without a separate prompt.
/// It is handed to the page for copying only and never rendered as text.
#[tauri::command]
pub(crate) async fn lms_drive_webdav_mount(window: WebviewWindow) -> Result<Value, String> {
    crate::main_only(&window)?;
    let status = status();
    if !status.running {
        return Err("WebDAV 还没有启动".into());
    }
    let token = server()
        .config
        .lock()
        .map(|config| config.token.clone())
        .unwrap_or_default();
    if token.is_empty() {
        return Err("WebDAV 密码尚未生成".into());
    }
    Ok(json!({
        "url": format!("http://{USERNAME}:{token}@127.0.0.1:{}/", status.port),
        "address": status.address,
        "username": USERNAME,
        "password": token,
    }))
}

#[tauri::command]
pub(crate) async fn lms_drive_webdav_refresh(
    window: WebviewWindow,
    app: AppHandle,
) -> Result<Value, String> {
    crate::main_only(&window)?;
    let (added, removed) = refresh_now(&app).await?;
    Ok(json!({ "added": added, "removed": removed }))
}

// ---------------------------------------------------------------------------
// HTTP handling
// ---------------------------------------------------------------------------

async fn handle(app: AppHandle, request: Request<Incoming>) -> Reply {
    if !authorized(&request) {
        return Response::builder()
            .status(StatusCode::UNAUTHORIZED)
            .header(header::WWW_AUTHENTICATE, "Basic realm=\"XJTU Launcher\"")
            .body(full(Bytes::new()))
            .unwrap_or_else(|_| Response::new(full(Bytes::new())));
    }
    let method = request.method().as_str().to_ascii_uppercase();
    let path = request.uri().path().to_string();
    match method.as_str() {
        "OPTIONS" => options(),
        "PROPFIND" => propfind(&request, &path),
        "GET" | "HEAD" => get(&app, &path, method == "HEAD").await,
        "PUT" => put(&app, request, &path).await,
        "DELETE" => delete(&app, &path).await,
        "MKCOL" => mkcol(&app, &path).await,
        "MOVE" => move_node(&app, &request, &path).await,
        "PROPPATCH" => propstat_ok(&path),
        "LOCK" => lock_reply(),
        "UNLOCK" => empty(StatusCode::NO_CONTENT),
        _ => text(StatusCode::METHOD_NOT_ALLOWED, "不支持的方法"),
    }
}

fn authorized(request: &Request<Incoming>) -> bool {
    let Some(value) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let Some(encoded) = value.strip_prefix("Basic ") else {
        return false;
    };
    use base64::Engine;
    let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(encoded.trim()) else {
        return false;
    };
    let Ok(decoded) = String::from_utf8(decoded) else {
        return false;
    };
    let expected = server()
        .config
        .lock()
        .map(|config| format!("{USERNAME}:{}", config.token))
        .unwrap_or_default();
    decoded == expected
}

fn options() -> Reply {
    Response::builder()
        .status(StatusCode::OK)
        .header("DAV", "1, 2")
        .header("MS-Author-Via", "DAV")
        .header(
            header::ALLOW,
            "OPTIONS, GET, HEAD, PUT, DELETE, PROPFIND, PROPPATCH, MKCOL, MOVE, LOCK, UNLOCK",
        )
        .header(header::CONTENT_LENGTH, "0")
        .body(full(Bytes::new()))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

fn propfind(request: &Request<Incoming>, path: &str) -> Reply {
    let segments = decode_path(path);
    let depth = request
        .headers()
        .get("depth")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("1");
    let Ok(vfs) = server().vfs.lock() else {
        return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
    };
    match multistatus(&vfs, &segments, depth) {
        Ok(body) => xml(StatusCode::MULTI_STATUS, body),
        Err(status) if status == StatusCode::NOT_FOUND => text(status, "路径不存在"),
        Err(status) => text(status, "无法生成目录信息"),
    }
}

fn multistatus(vfs: &Vfs, segments: &[String], depth: &str) -> Result<String, StatusCode> {
    let mut entries: Vec<(String, Option<&VfsNode>)> = Vec::new();
    if segments.is_empty() {
        entries.push(("思源网盘".into(), None));
        if depth != "0" {
            for node in vfs.children(ROOT) {
                entries.push((node.name.clone(), Some(node)));
            }
        }
    } else {
        let Some(target) = vfs.resolve(segments) else {
            return Err(StatusCode::NOT_FOUND);
        };
        entries.push((target.name.clone(), Some(target)));
        if depth != "0" && target.kind == "folder" {
            for node in vfs.children(&target.id) {
                entries.push((node.name.clone(), Some(node)));
            }
        }
    }

    let mut body = String::from(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<D:multistatus xmlns:D=\"DAV:\">",
    );
    for (index, (name, node)) in entries.iter().enumerate() {
        let mut href_segments = segments.to_vec();
        if index > 0 {
            href_segments.push(name.clone());
        }
        let is_dir = match node {
            None => true,
            Some(node) => node.kind == "folder",
        };
        let href = href(&href_segments, is_dir);
        body.push_str("<D:response><D:href>");
        body.push_str(&xml_escape(&href));
        body.push_str("</D:href><D:propstat><D:prop><D:displayname>");
        body.push_str(&xml_escape(name));
        body.push_str("</D:displayname>");
        let modified = node
            .and_then(|node| node.modified.clone())
            .or_else(|| vfs.updated_at.clone())
            .unwrap_or_default();
        body.push_str("<D:getlastmodified>");
        body.push_str(&http_date(&modified));
        body.push_str("</D:getlastmodified>");
        if is_dir {
            body.push_str("<D:resourcetype><D:collection/></D:resourcetype>");
        } else {
            let node = node.expect("file entry always has a node");
            body.push_str("<D:resourcetype/>");
            body.push_str(&format!(
                "<D:getcontentlength>{}</D:getcontentlength>",
                node.size
            ));
            body.push_str("<D:getcontenttype>");
            body.push_str(&xml_escape(content_type(&node.name)));
            body.push_str("</D:getcontenttype>");
            body.push_str(&format!(
                "<D:getetag>\"{}-{}\"</D:getetag>",
                node.remote_id, node.size
            ));
        }
        body.push_str("</D:prop><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response>");
    }
    body.push_str("</D:multistatus>");
    Ok(body)
}

async fn get(app: &AppHandle, path: &str, head_only: bool) -> Reply {
    let segments = decode_path(path);
    if segments.is_empty() {
        return text(StatusCode::METHOD_NOT_ALLOWED, "不能直接下载根目录");
    }
    let node = {
        let Ok(vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        match vfs.resolve(&segments) {
            Some(node) => node.clone(),
            None => return text(StatusCode::NOT_FOUND, "路径不存在"),
        }
    };
    if node.kind == "folder" {
        return text(StatusCode::METHOD_NOT_ALLOWED, "文件夹不能直接下载");
    }
    if node.kind == "chunked" {
        return get_chunked(app, &node, head_only).await;
    }
    if node.remote_id == 0 {
        return Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, content_type(&node.name))
            .header(header::CONTENT_LENGTH, "0")
            .body(full(Bytes::new()))
            .unwrap_or_else(|_| Response::new(full(Bytes::new())));
    }
    if node.size > MAX_DOWNLOAD {
        return text(StatusCode::PAYLOAD_TOO_LARGE, "文件过大，请在本应用里下载");
    }
    let id = node.remote_id;
    let result = {
        let state = app.state::<crate::AppState>();
        run_with_context_fast(app, &state, move |ctx| async move {
            ctx.api().lms().download(id).await
        })
        .await
    };
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(message) => return text(StatusCode::BAD_GATEWAY, &message),
    };
    let length = bytes.len();
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type(&node.name))
        .header(header::CONTENT_LENGTH, length);
    if let Some(modified) = node.modified.as_deref() {
        builder = builder.header(header::LAST_MODIFIED, http_date(modified));
    }
    builder
        .body(full(if head_only {
            Bytes::new()
        } else {
            Bytes::from(bytes)
        }))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

/// Stream a chunked upload. The manifest and part ids are read before the
/// headers go out, so Finder gets the real content length; parts are then
/// downloaded one at a time and pushed into the response body.
async fn get_chunked(app: &AppHandle, node: &VfsNode, head_only: bool) -> Reply {
    let manifest_id = node.remote_id;
    let parent = node.remote_parent;
    let plan = {
        let state = app.state::<crate::AppState>();
        run_with_context_fast(app, &state, move |ctx| async move {
            chunk_plan(&ctx.api().lms(), parent, manifest_id).await
        })
        .await
    };
    let (manifest, ids) = match plan {
        Ok(plan) => plan,
        Err(message) => return text(StatusCode::BAD_GATEWAY, &message),
    };
    let total = if manifest.size > 0 {
        manifest.size
    } else {
        manifest.parts.iter().map(|part| part.size).sum()
    };
    if total > MAX_CHUNKED_DOWNLOAD {
        return text(StatusCode::PAYLOAD_TOO_LARGE, "分片文件超过 2 GB，无法下载");
    }
    let mut builder = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type(&node.name))
        .header(header::CONTENT_LENGTH, total);
    if let Some(modified) = node.modified.as_deref() {
        builder = builder.header(header::LAST_MODIFIED, http_date(modified));
    }
    if head_only {
        return builder
            .body(full(Bytes::new()))
            .unwrap_or_else(|_| Response::new(full(Bytes::new())));
    }
    let (sender, receiver) = mpsc::channel(1);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let state = app.state::<crate::AppState>();
        let ctx = match super::lms_drive::build_context_fast(&state).await {
            Ok(ctx) => ctx,
            Err(failure) => {
                let _ = sender
                    .send(Err(chunk_error(failure.message().to_string())))
                    .await;
                return;
            }
        };
        for (part, id) in manifest.parts.iter().zip(ids) {
            let archive = match ctx.api().lms().download(id).await {
                Ok(bytes) => bytes,
                Err(error) => {
                    let _ = sender
                        .send(Err(chunk_error(format!(
                            "下载分片 {} 失败：{error}",
                            part.name
                        ))))
                        .await;
                    return;
                }
            };
            let range = match chunk_payload_range(&archive, part) {
                Ok(range) => range,
                Err(message) => {
                    let _ = sender.send(Err(chunk_error(message))).await;
                    return;
                }
            };
            // `Bytes::from` takes ownership of the archive; `slice` keeps the
            // payload as a zero-copy view instead of doubling 256 MB.
            if sender
                .send(Ok(Bytes::from(archive).slice(range)))
                .await
                .is_err()
            {
                return;
            }
        }
    });
    builder
        .body(ChannelBody { receiver }.boxed())
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

async fn put(app: &AppHandle, request: Request<Incoming>, path: &str) -> Reply {
    let segments = decode_path(path);
    let Some(name) = segments.last().cloned() else {
        return text(StatusCode::METHOD_NOT_ALLOWED, "不能写入根目录");
    };
    let parent_segments = &segments[..segments.len() - 1];
    let name = lms_drive_vfs::sanitize_name(&name);
    let junk = name == ".DS_Store" || name.starts_with("._");

    let temp = std::env::temp_dir().join(format!(
        "xjtu-launcher-webdav-{}.tmp",
        uuid::Uuid::new_v4().simple()
    ));
    if let Err(message) = write_body(request, &temp).await {
        let _ = tokio::fs::remove_file(&temp).await;
        return text(StatusCode::BAD_REQUEST, &message);
    }
    let size = tokio::fs::metadata(&temp)
        .await
        .map(|meta| meta.len())
        .unwrap_or(0);
    if junk {
        // Finder 自动写出的元数据文件不放进思源；回复成功避免它反复重试。
        let _ = tokio::fs::remove_file(&temp).await;
        return empty(StatusCode::CREATED);
    }
    if size == 0 {
        // macOS 建文件时先 PUT 一个 0 字节占位，再在关闭文件时写入内容。
        // 这里只记一个本地占位节点，等真正的 PUT 到来再上传。
        let _ = tokio::fs::remove_file(&temp).await;
        return put_placeholder(app, parent_segments, &name).await;
    }

    let _guard = server().write_lock.lock().await;
    let parent = {
        let Ok(vfs) = server().vfs.lock() else {
            let _ = tokio::fs::remove_file(&temp).await;
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        if parent_segments.is_empty() {
            Some((ROOT.to_string(), 0))
        } else {
            vfs.resolve(parent_segments)
                .and_then(|node| (node.kind == "folder").then(|| (node.id.clone(), node.remote_id)))
        }
    };
    let Some((parent_id, remote_parent)) = parent else {
        let _ = tokio::fs::remove_file(&temp).await;
        return text(StatusCode::CONFLICT, "上级文件夹不存在");
    };
    let existing = server()
        .vfs
        .lock()
        .ok()
        .and_then(|vfs| vfs.child(&parent_id, &name).cloned());
    if existing.as_ref().is_some_and(|node| node.kind == "folder") {
        let _ = tokio::fs::remove_file(&temp).await;
        return text(StatusCode::CONFLICT, "同名文件夹已存在");
    }
    let created = existing.is_none();
    let old_ids = match existing.as_ref() {
        Some(old) if old.kind == "chunked" => chunk_ids(app, old).await,
        Some(old) if old.remote_id > 0 => vec![old.remote_id],
        _ => Vec::new(),
    };

    let app_handle = app.clone();
    let upload_name = name.clone();
    let result = {
        let state = app.state::<crate::AppState>();
        run_with_context_fast(app, &state, |ctx| {
            let temp = temp.clone();
            let upload_name = upload_name.clone();
            async move {
                let api = ctx.api();
                let lms = api.lms();
                if size <= SMALL_UPLOAD_LIMIT {
                    let bytes = tokio::fs::read(&temp)
                        .await
                        .map_err(|error| xjtu_login_core::Error::Network(error.to_string()))?;
                    let value = lms
                        .upload(
                            remote_parent,
                            &upload_name,
                            bytes,
                            super::lms_drive::content_type(&upload_name),
                        )
                        .await?;
                    let id = value.get("id").and_then(json_u64).unwrap_or(0);
                    Ok((id, false, size))
                } else {
                    let manifest = large::upload_large_file(
                        &lms,
                        remote_parent,
                        &upload_name,
                        &temp,
                        super::lms_drive::CHUNK_SIZE,
                    )
                    .await?;
                    let manifest_name = format!("{upload_name}.manifest.txt");
                    let id = remote_children(&lms, remote_parent)
                        .await?
                        .into_iter()
                        .find(|item| item.name == manifest_name)
                        .map(|item| item.id)
                        .unwrap_or(0);
                    let total = manifest.get("size").and_then(Value::as_u64).unwrap_or(size);
                    Ok((id, true, total))
                }
            }
        })
        .await
    };
    let _ = tokio::fs::remove_file(&temp).await;

    let (remote_id, chunked, total) = match result {
        Ok(value) => value,
        Err(message) => return text(StatusCode::BAD_GATEWAY, &message),
    };
    if remote_id == 0 {
        return text(StatusCode::BAD_GATEWAY, "上传完成但没有拿到文件标识");
    }

    // 旧版本 id 在上传前收集；上传完成后再按 id 删除，绝不会误删同名的新分片。
    delete_remote_ids(app, old_ids).await;

    let mut vfs = match server().vfs.lock() {
        Ok(vfs) => vfs,
        Err(_) => return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用"),
    };
    let modified = Some(Utc::now().to_rfc3339());
    if let Some(old) = existing {
        if let Some(node) = vfs.node_mut(&old.id) {
            node.remote_id = remote_id;
            node.size = total;
            node.kind = if chunked { "chunked" } else { "file" }.into();
            node.modified = modified;
        }
    } else {
        vfs.insert(VfsNode {
            id: uuid::Uuid::new_v4().simple().to_string(),
            parent: parent_id,
            name,
            kind: if chunked { "chunked" } else { "file" }.into(),
            remote_id,
            remote_parent,
            size: total,
            modified,
        });
    }
    let _ = persist(&app_handle, &vfs);
    drop(vfs);
    empty(if created {
        StatusCode::CREATED
    } else {
        StatusCode::NO_CONTENT
    })
}

async fn put_placeholder(app: &AppHandle, parent_segments: &[String], name: &str) -> Reply {
    let _guard = server().write_lock.lock().await;
    let parent = {
        let Ok(vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        if parent_segments.is_empty() {
            Some((ROOT.to_string(), 0))
        } else {
            vfs.resolve(parent_segments)
                .and_then(|node| (node.kind == "folder").then(|| (node.id.clone(), node.remote_id)))
        }
    };
    let Some((parent_id, remote_parent)) = parent else {
        return text(StatusCode::CONFLICT, "上级文件夹不存在");
    };
    let mut vfs = match server().vfs.lock() {
        Ok(vfs) => vfs,
        Err(_) => return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用"),
    };
    if let Some(existing) = vfs.child(&parent_id, name) {
        if existing.kind == "folder" {
            return text(StatusCode::CONFLICT, "同名文件夹已存在");
        }
        return empty(StatusCode::NO_CONTENT);
    }
    vfs.insert(VfsNode {
        id: uuid::Uuid::new_v4().simple().to_string(),
        parent: parent_id,
        name: name.to_string(),
        kind: "file".into(),
        remote_id: 0,
        remote_parent,
        size: 0,
        modified: Some(Utc::now().to_rfc3339()),
    });
    let _ = persist(app, &vfs);
    empty(StatusCode::CREATED)
}

async fn delete(app: &AppHandle, path: &str) -> Reply {
    let segments = decode_path(path);
    let Some(node) = ({
        let Ok(vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        vfs.resolve(&segments).cloned()
    }) else {
        return text(StatusCode::NOT_FOUND, "路径不存在");
    };

    let _guard = server().write_lock.lock().await;
    let removed = {
        let Ok(mut vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        vfs.remove_subtree(&node.id)
    };
    for item in removed.iter().filter(|item| item.kind != "folder") {
        remove_remote_file(app, item).await;
    }
    // 远端文件夹只有在没有其他虚拟节点仍指向它时才删除，避免误伤已经
    // 虚拟移动出去的文件（它们仍物理留在这个目录里）。
    let still_used: HashSet<u64> = server()
        .vfs
        .lock()
        .map(|vfs| vfs.nodes.iter().map(|node| node.remote_parent).collect())
        .unwrap_or_default();
    let state = app.state::<crate::AppState>();
    for folder in removed.iter().filter(|item| item.kind == "folder").rev() {
        if still_used.contains(&folder.remote_id) {
            continue;
        }
        let id = folder.remote_id;
        let _ = run_with_context_fast(app, &state, move |ctx| async move {
            let _ = ctx.api().lms().delete_upload(id).await;
            Ok(())
        })
        .await;
    }
    if let Ok(vfs) = server().vfs.lock() {
        let _ = persist(app, &vfs);
    }
    empty(StatusCode::NO_CONTENT)
}

async fn mkcol(app: &AppHandle, path: &str) -> Reply {
    let segments = decode_path(path);
    let Some(name) = segments.last().cloned() else {
        return text(StatusCode::METHOD_NOT_ALLOWED, "不能创建根目录");
    };
    let name = lms_drive_vfs::sanitize_name(&name);
    let parent_segments = &segments[..segments.len() - 1];
    let _guard = server().write_lock.lock().await;
    let parent = {
        let Ok(vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        if parent_segments.is_empty() {
            Some((ROOT.to_string(), 0))
        } else {
            vfs.resolve(parent_segments)
                .and_then(|node| (node.kind == "folder").then(|| (node.id.clone(), node.remote_id)))
        }
    };
    let Some((parent_id, remote_parent)) = parent else {
        return text(StatusCode::CONFLICT, "上级文件夹不存在");
    };
    if server()
        .vfs
        .lock()
        .ok()
        .and_then(|vfs| vfs.child(&parent_id, &name).map(|_| ()))
        .is_some()
    {
        return text(StatusCode::METHOD_NOT_ALLOWED, "同名文件或文件夹已存在");
    }

    let create_name = name.clone();
    let result = {
        let state = app.state::<crate::AppState>();
        run_with_context_fast(app, &state, |ctx| {
            let create_name = create_name.clone();
            async move {
                let api = ctx.api();
                let lms = api.lms();
                let value = lms.create_folder(remote_parent, &create_name).await?;
                let mut id = value.get("id").and_then(json_u64).unwrap_or(0);
                if id == 0 {
                    id = remote_children(&lms, remote_parent)
                        .await?
                        .into_iter()
                        .find(|item| item.is_folder && item.name == create_name)
                        .map(|item| item.id)
                        .unwrap_or(0);
                }
                Ok(id)
            }
        })
        .await
    };
    let remote_id = match result {
        Ok(id) if id > 0 => id,
        Ok(_) => return text(StatusCode::BAD_GATEWAY, "创建成功但拿不到文件夹标识"),
        Err(message) => return text(StatusCode::BAD_GATEWAY, &message),
    };
    let mut vfs = match server().vfs.lock() {
        Ok(vfs) => vfs,
        Err(_) => return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用"),
    };
    let node = vfs.folder_node(&parent_id, &name, remote_id, remote_parent);
    vfs.insert(node);
    let _ = persist(app, &vfs);
    empty(StatusCode::CREATED)
}

async fn move_node(app: &AppHandle, request: &Request<Incoming>, path: &str) -> Reply {
    let Some(destination) = request
        .headers()
        .get("destination")
        .and_then(|value| value.to_str().ok())
    else {
        return text(StatusCode::BAD_REQUEST, "缺少 Destination 头");
    };
    let destination_path = destination_path(destination);
    let source = decode_path(path);
    let target = decode_path(&destination_path);
    if source.is_empty() || target.is_empty() {
        return text(StatusCode::FORBIDDEN, "不能移动根目录");
    }
    let _guard = server().write_lock.lock().await;
    let (node, target_parent, overwrite) = {
        let Ok(vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        let Some(node) = vfs.resolve(&source).cloned() else {
            return text(StatusCode::NOT_FOUND, "源路径不存在");
        };
        let parent_segments = &target[..target.len() - 1];
        let parent = if parent_segments.is_empty() {
            Some((ROOT.to_string(), 0))
        } else {
            vfs.resolve(parent_segments)
                .and_then(|node| (node.kind == "folder").then(|| (node.id.clone(), node.remote_id)))
        };
        let Some((parent_id, _)) = parent else {
            return text(StatusCode::CONFLICT, "目标文件夹不存在");
        };
        // 不能把文件夹移动到它自己的子树里。
        let mut cursor = parent_id.clone();
        while cursor != ROOT {
            if cursor == node.id {
                return text(StatusCode::CONFLICT, "不能移动到自身的子文件夹");
            }
            let Some(parent_node) = vfs.node(&cursor) else {
                break;
            };
            cursor = parent_node.parent.clone();
        }
        let overwrite = request
            .headers()
            .get("overwrite")
            .and_then(|value| value.to_str().ok())
            .map(|value| !value.eq_ignore_ascii_case("F"))
            .unwrap_or(true);
        (node, parent_id, overwrite)
    };
    let name = lms_drive_vfs::sanitize_name(target.last().unwrap());

    if let Ok(vfs) = server().vfs.lock() {
        if let Some(existing) = vfs.child(&target_parent, &name) {
            if existing.id != node.id && !overwrite {
                return text(StatusCode::PRECONDITION_FAILED, "目标已存在");
            }
            if existing.id != node.id {
                return text(StatusCode::CONFLICT, "目标已存在");
            }
        }
    }

    {
        let Ok(mut vfs) = server().vfs.lock() else {
            return text(StatusCode::INTERNAL_SERVER_ERROR, "网盘索引不可用");
        };
        if let Some(slot) = vfs.node_mut(&node.id) {
            slot.parent = target_parent.clone();
            slot.name = name.clone();
        }
        let _ = persist(app, &vfs);
    }

    // 文件名变更尽量同步到思源；跨文件夹移动没有接口，只改本地索引。
    if node.kind == "file" {
        let _ = rename_remote(app, &node, &name).await;
    }
    empty(StatusCode::CREATED)
}

fn destination_path(destination: &str) -> String {
    url::Url::parse(destination)
        .map(|url| url.path().to_string())
        .unwrap_or_else(|_| destination.to_string())
}

/// 分片文件的清单 id 与所有分片 id。先收集再上传新版本，可以避免删到
/// 同名的新分片。
async fn chunk_ids(app: &AppHandle, node: &VfsNode) -> Vec<u64> {
    let parent = node.remote_parent;
    let manifest_id = node.remote_id;
    let state = app.state::<crate::AppState>();
    run_with_context_fast(app, &state, move |ctx| async move {
        let lms = ctx.api().lms();
        let mut ids = vec![manifest_id];
        // The manifest owns the part names; using them keeps delete working
        // after the virtual folder entry was renamed locally.
        if let Ok(manifest) = chunk_manifest_by_id(&lms, manifest_id).await {
            if let Ok(items) = remote_children(&lms, parent).await {
                for part in &manifest.parts {
                    if let Some(item) = items
                        .iter()
                        .find(|item| !item.is_folder && item.name == part.name)
                    {
                        ids.push(item.id);
                    }
                }
            }
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    })
    .await
    .unwrap_or_else(|_| vec![manifest_id])
}

async fn delete_remote_ids(app: &AppHandle, ids: Vec<u64>) {
    if ids.is_empty() {
        return;
    }
    let state = app.state::<crate::AppState>();
    let _ = run_with_context_fast(app, &state, |ctx| {
        let ids = ids.clone();
        async move {
            let lms = ctx.api().lms();
            for id in ids {
                let _ = lms.delete_upload(id).await;
            }
            Ok(())
        }
    })
    .await;
}

async fn remove_remote_file(app: &AppHandle, node: &VfsNode) {
    if node.remote_id == 0 {
        return;
    }
    let ids = if node.kind == "chunked" {
        chunk_ids(app, node).await
    } else {
        vec![node.remote_id]
    };
    delete_remote_ids(app, ids).await;
}

/// 文件名变更同步到思源。服务端会自己追加原扩展名，所以只传主干名；
/// 扩展名变了就放弃远端改名，虚拟树仍然按新名字显示。
async fn rename_remote(app: &AppHandle, node: &VfsNode, new_name: &str) -> Result<(), String> {
    if node.remote_id == 0 {
        return Ok(());
    }
    let id = node.remote_id;
    let old_extension = node.name.rsplit('.').next().unwrap_or_default().to_string();
    let (stem, new_extension) = match new_name.rsplit_once('.') {
        Some((stem, extension)) => (stem.to_string(), extension.to_string()),
        None => (new_name.to_string(), old_extension.clone()),
    };
    if old_extension != new_extension {
        return Ok(());
    }
    let state = app.state::<crate::AppState>();
    run_with_context_fast(app, &state, |ctx| {
        let stem = stem.clone();
        async move { ctx.api().lms().rename(id, &stem).await.map(|_| ()) }
    })
    .await
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

async fn write_body(request: Request<Incoming>, path: &std::path::Path) -> Result<(), String> {
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|error| format!("无法创建临时文件：{error}"))?;
    let mut body = request.into_body();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|error| format!("{BODY_LIMIT_HINT}：{error}"))?;
        if let Some(data) = frame.data_ref() {
            file.write_all(data)
                .await
                .map_err(|error| format!("写入临时文件失败：{error}"))?;
        }
    }
    file.flush()
        .await
        .map_err(|error| format!("写入临时文件失败：{error}"))?;
    Ok(())
}

fn decode_path(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|segment| !segment.is_empty())
        .map(|segment| {
            percent_encoding::percent_decode_str(segment)
                .decode_utf8_lossy()
                .to_string()
        })
        .filter(|segment| !segment.is_empty() && segment != ".")
        .collect()
}

fn href(segments: &[String], is_dir: bool) -> String {
    if segments.is_empty() {
        return "/".into();
    }
    let path = segments
        .iter()
        .map(|segment| encode_segment(segment))
        .collect::<Vec<_>>()
        .join("/");
    format!("/{path}{}", if is_dir { "/" } else { "" })
}

fn encode_segment(segment: &str) -> String {
    const RESERVED: &percent_encoding::AsciiSet = &percent_encoding::CONTROLS
        .add(b' ')
        .add(b'"')
        .add(b'#')
        .add(b'<')
        .add(b'>')
        .add(b'?')
        .add(b'`')
        .add(b'{')
        .add(b'}')
        .add(b'%');
    percent_encoding::utf8_percent_encode(segment, RESERVED).to_string()
}

fn xml_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn http_date(value: &str) -> String {
    let parsed = DateTime::parse_from_rfc3339(value)
        .map(|time| time.with_timezone(&Utc))
        .or_else(|_| {
            chrono::NaiveDateTime::parse_from_str(value, "%Y-%m-%d %H:%M:%S")
                .map(|time| time.and_utc())
        })
        .unwrap_or_else(|_| Utc::now());
    parsed.format("%a, %d %b %Y %H:%M:%S GMT").to_string()
}

fn xml(status: StatusCode, body: String) -> Reply {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .body(full(Bytes::from(body)))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

fn text(status: StatusCode, message: &str) -> Reply {
    Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .body(full(Bytes::from(message.to_string())))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

fn empty(status: StatusCode) -> Reply {
    Response::builder()
        .status(status)
        .body(full(Bytes::new()))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

fn propstat_ok(path: &str) -> Reply {
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><D:multistatus xmlns:D=\"DAV:\"><D:response><D:href>{}</D:href><D:propstat><D:prop/><D:status>HTTP/1.1 200 OK</D:status></D:propstat></D:response></D:multistatus>",
        xml_escape(path)
    );
    xml(StatusCode::MULTI_STATUS, body)
}

fn lock_reply() -> Reply {
    let token = format!("opaquelocktoken:{}", uuid::Uuid::new_v4().simple());
    let body = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?><D:prop xmlns:D=\"DAV:\"><D:lockdiscovery><D:activelock><D:locktype><D:write/></D:locktype><D:lockscope><D:exclusive/></D:lockscope><D:depth>infinity</D:depth><D:timeout>Second-3600</D:timeout><D:locktoken><D:href>{token}</D:href></D:locktoken></D:activelock></D:lockdiscovery></D:prop>"
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
        .header("Lock-Token", format!("<{token}>"))
        .body(full(Bytes::from(body)))
        .unwrap_or_else(|_| Response::new(full(Bytes::new())))
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_and_encodes_paths_round_trip() {
        let segments = decode_path("/%E8%AF%BE%E7%A8%8B/a%20b.txt");
        assert_eq!(segments, vec!["课程".to_string(), "a b.txt".to_string()]);
        assert_eq!(href(&segments, false), "/%E8%AF%BE%E7%A8%8B/a%20b.txt");
        assert_eq!(href(&[], true), "/");
    }

    #[test]
    fn destination_accepts_full_urls_and_paths() {
        assert_eq!(
            destination_path("http://127.0.0.1:52147/x/y.txt"),
            "/x/y.txt"
        );
        assert_eq!(destination_path("/x/y.txt"), "/x/y.txt");
    }

    #[test]
    fn xml_and_dates_are_escaped() {
        assert_eq!(xml_escape("a&b<c>"), "a&amp;b&lt;c&gt;");
        assert_eq!(
            http_date("2026-12-01T10:00:00Z"),
            "Tue, 01 Dec 2026 10:00:00 GMT"
        );
    }

    fn remote_item(
        id: u64,
        name: &str,
        folder: bool,
        size: u64,
    ) -> crate::features::lms_drive::DriveItem {
        crate::features::lms_drive::DriveItem {
            id,
            name: name.into(),
            is_folder: folder,
            size,
            created_at: Some("2026-12-01T10:00:00Z".into()),
            updated_at: None,
            parent_id: None,
            references: None,
            kind: if folder { "folder" } else { "text" }.into(),
            extension: String::new(),
        }
    }

    #[test]
    fn propfind_lists_collections_and_file_metadata() {
        let mut vfs = Vfs::new("x".into());
        vfs.merge(&[
            lms_drive_vfs::RemoteEntry {
                parent: 0,
                item: remote_item(1, "课程", true, 0),
            },
            lms_drive_vfs::RemoteEntry {
                parent: 1,
                item: remote_item(2, "a.txt", false, 42),
            },
        ]);
        let root = multistatus(&vfs, &[], "1").unwrap();
        assert!(root.contains("<D:href>/</D:href>"));
        assert!(root.contains("<D:href>/%E8%AF%BE%E7%A8%8B/</D:href>"));
        assert!(root.contains("<D:collection/>"));
        let course = multistatus(&vfs, &["课程".to_string()], "1").unwrap();
        assert!(course.contains("a.txt"));
        assert!(course.contains("<D:getcontentlength>42</D:getcontentlength>"));
        assert!(course.contains("text/plain"));
    }

    #[test]
    fn empty_and_dot_segments_are_dropped() {
        assert_eq!(
            decode_path("//a/./b/"),
            vec!["a".to_string(), "b".to_string()]
        );
    }
}
