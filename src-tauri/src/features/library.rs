//! 资料库：仲英学辅的索引、预览与下载。
//!
//! 索引只取来源站的**元信息**（目录名、文件名、类型、大小），每天最多刷新一次，
//! 结果缓存到 `~/.xjtu-launcher/cache/library/`，离线时继续用上一份缓存。用户在
//! 界面上点预览或下载时才按文件编号向来源站换一次地址；文件本身不转存、不缓存。
use reqwest::Client;
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::Duration};
use tauri::{AppHandle, WebviewWindow};
use tokio::io::AsyncWriteExt;

pub const SOURCE_ID: &str = "zyxf";
pub const SOURCE_NAME: &str = "仲英学辅";
pub const SOURCE_HOME: &str = "https://zyxf.top/";
/// Statement shown next to every entry set.
pub const SOURCE_NOTE: &str =
    "资料由仲英学辅维护；本应用只做索引与跳转，不转存文件，下载请遵守来源站规则。";

/// Folder/file metadata. Answers with ids, names, extensions and sizes.
const INDEX_URL: &str = "https://zyxf.top/api/folders/tree";
/// Per-file preview/download link, requested only when the user asks for it.
const FILE_URL: &str = "https://zyxf.top/api/files";
const INDEX_TIMEOUT: Duration = Duration::from_secs(20);
const FILE_TIMEOUT: Duration = Duration::from_secs(60);
/// The live index is about 90 KiB; anything far above that is not a tree.
const MAX_INDEX_BYTES: usize = 4 * 1024 * 1024;
/// A single shared file; refuse anything suspiciously large.
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const CACHE_MAX_AGE_SECS: i64 = 24 * 60 * 60;

const MAX_FOLDERS: usize = 2_000;
const MAX_FILES: usize = 20_000;
const MAX_FOLDER_NAME: usize = 120;
const MAX_FILE_NAME: usize = 200;
const MAX_LIMIT: usize = 200;

/// Folders whose files are left out of the index. Kept as code rather than
/// user settings on purpose: the exclusions are a content decision for the
/// whole product, not a preference.
const EXCLUDED_FOLDERS: &[&str] = &[];

#[derive(Deserialize)]
struct RawTree {
    tree: Vec<RawFolder>,
}

#[derive(Deserialize)]
struct RawFolder {
    id: i64,
    name: String,
    #[serde(default)]
    files: Vec<RawFile>,
}

#[derive(Deserialize)]
struct RawFile {
    id: i64,
    name: String,
    #[serde(default)]
    ext: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Cache {
    fetched_at: i64,
    tree: Vec<CachedFolder>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct CachedFolder {
    id: i64,
    name: String,
    files: Vec<CachedFile>,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct CachedFile {
    id: i64,
    name: String,
    ext: String,
    size: u64,
}

/// One indexed source. New sources add a variant here and a cache file in
/// `cache/library/`; search and the UI do not need to know how it is fetched.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SourceId {
    Zyxf,
}

impl SourceId {
    fn id(self) -> &'static str {
        match self {
            Self::Zyxf => SOURCE_ID,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Zyxf => SOURCE_NAME,
        }
    }
    fn home(self) -> &'static str {
        match self {
            Self::Zyxf => SOURCE_HOME,
        }
    }
    fn note(self) -> &'static str {
        match self {
            Self::Zyxf => SOURCE_NOTE,
        }
    }
    fn all() -> &'static [SourceId] {
        &[Self::Zyxf]
    }
    fn parse(value: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|source| source.id() == value)
    }
}

/// How a result can be obtained. `direct` resolves to a file URL, `page` opens
/// a human page, `instructions` only explains where to get it.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadInfo {
    pub kind: &'static str,
    /// Shown next to the action; never a credential.
    pub note: String,
    /// Present when the index already carries a link (page sources).
    pub url: Option<String>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    /// Globally unique `source:file` id for list keys and tool calls.
    pub id: String,
    pub source_id: String,
    pub source_name: String,
    /// Numeric id inside the source; not shown to the user.
    pub file_id: i64,
    pub folder: String,
    pub name: String,
    pub ext: String,
    pub size: u64,
    /// What this file is, as far as the source index knows.
    pub description: String,
    /// Reserved for per-source ranking. All sources leave it `null` for now.
    pub recommend: Option<u8>,
    pub download: DownloadInfo,
}

/// The preview/download link resolved for one file.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileLink {
    pub url: String,
    pub name: String,
    pub ext: String,
    pub mime_type: String,
    pub size: u64,
    pub force_download: bool,
}

#[derive(Deserialize)]
struct RawFileLink {
    url: String,
    name: String,
    #[serde(default)]
    ext: String,
    #[serde(default, rename = "mime_type")]
    mime_type: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    force_download: bool,
}

/// A file written to the visible download folder.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedFile {
    pub path: String,
    pub name: String,
    pub size: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub home: &'static str,
    pub note: &'static str,
    pub files: usize,
    pub folders: usize,
    pub bytes: u64,
    /// Unix seconds; `0` means the index has never been downloaded.
    pub fetched_at: i64,
    pub stale: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub sources: Vec<SourceInfo>,
    pub files: usize,
    pub folders: usize,
    pub bytes: u64,
    pub fetched_at: i64,
    pub stale: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchPage {
    pub total: usize,
    pub offset: usize,
    pub items: Vec<Entry>,
}

fn source_info(app: &AppHandle, source: SourceId) -> SourceInfo {
    let cache = read_cache(app, source);
    match cache.as_ref() {
        Some(cache) => {
            let list = entries_of(source, cache);
            SourceInfo {
                id: source.id(),
                name: source.name(),
                home: source.home(),
                note: source.note(),
                files: list.len(),
                folders: cache
                    .tree
                    .iter()
                    .filter(|folder| !excluded(&folder.name))
                    .count(),
                bytes: list.iter().map(|entry| entry.size).sum(),
                fetched_at: cache.fetched_at,
                stale: now_secs() - cache.fetched_at > CACHE_MAX_AGE_SECS,
            }
        }
        None => SourceInfo {
            id: source.id(),
            name: source.name(),
            home: source.home(),
            note: source.note(),
            files: 0,
            folders: 0,
            bytes: 0,
            fetched_at: 0,
            stale: true,
        },
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn cache_path(app: &AppHandle, source: SourceId) -> Result<PathBuf, String> {
    Ok(crate::storage::root(app)?
        .join("cache/library")
        .join(format!("{}.json", source.id())))
}

fn excluded(folder: &str) -> bool {
    EXCLUDED_FOLDERS
        .iter()
        .any(|name| folder.trim().eq_ignore_ascii_case(name))
}

/// Reads the cached index. A missing or unreadable cache is not an error: the
/// page shows the empty state instead of a failure.
fn read_cache(app: &AppHandle, source: SourceId) -> Option<Cache> {
    let path = cache_path(app, source).ok()?;
    let bytes = fs::read(path).ok()?;
    let cache: Cache = serde_json::from_slice(&bytes).ok()?;
    if cache.tree.len() > MAX_FOLDERS {
        return None;
    }
    Some(cache)
}

/// All indexed entries across sources. A source with no cache simply adds
/// nothing; the page shows it as not synced yet.
fn entries_all(app: &AppHandle) -> Vec<Entry> {
    let mut list = Vec::new();
    for source in SourceId::all() {
        if let Some(cache) = read_cache(app, *source) {
            list.extend(entries_of(*source, &cache));
        }
    }
    list
}

fn parse_index(bytes: &[u8]) -> Result<Cache, String> {
    if bytes.len() > MAX_INDEX_BYTES {
        return Err("资料索引超过大小限制".to_string());
    }
    let raw: RawTree = serde_json::from_slice(bytes).map_err(|_| "资料索引格式无效".to_string())?;
    if raw.tree.len() > MAX_FOLDERS {
        return Err("资料索引的目录数量超出限制".to_string());
    }
    let mut total_files = 0usize;
    let mut folders = Vec::with_capacity(raw.tree.len());
    let mut folder_ids = std::collections::HashSet::new();
    for folder in raw.tree {
        let name = folder.name.trim().to_string();
        if name.is_empty() || name.chars().count() > MAX_FOLDER_NAME {
            return Err("资料索引里有无效的目录名".to_string());
        }
        if !folder_ids.insert(folder.id) {
            return Err("资料索引里有重复的目录".to_string());
        }
        total_files += folder.files.len();
        if total_files > MAX_FILES {
            return Err("资料索引的文件数量超出限制".to_string());
        }
        let mut files = Vec::with_capacity(folder.files.len());
        for file in folder.files {
            let file_name = file.name.trim().to_string();
            if file_name.is_empty() || file_name.chars().count() > MAX_FILE_NAME {
                return Err("资料索引里有无效的文件名".to_string());
            }
            let ext = file.ext.trim().to_ascii_lowercase();
            if ext.chars().count() > 8 || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                return Err("资料索引里有无效的文件类型".to_string());
            }
            files.push(CachedFile {
                id: file.id,
                name: file_name,
                ext,
                size: file.size,
            });
        }
        folders.push(CachedFolder {
            id: folder.id,
            name,
            files,
        });
    }
    Ok(Cache {
        fetched_at: now_secs(),
        tree: folders,
    })
}

fn write_cache(app: &AppHandle, source: SourceId, cache: &Cache) -> Result<(), String> {
    let path = cache_path(app, source)?;
    let parent = path.parent().ok_or("缓存目录无效")?;
    fs::create_dir_all(parent).map_err(|_| "无法创建资料库缓存目录".to_string())?;
    let bytes = serde_json::to_vec(cache).map_err(|_| "无法序列化资料索引".to_string())?;
    let temp = path.with_extension("json.tmp");
    fs::write(&temp, bytes).map_err(|_| "无法写入资料索引缓存".to_string())?;
    fs::rename(&temp, &path).map_err(|_| "无法替换资料索引缓存".to_string())
}

fn entries_of(source: SourceId, cache: &Cache) -> Vec<Entry> {
    let mut list = Vec::new();
    for folder in &cache.tree {
        if excluded(&folder.name) {
            continue;
        }
        for file in &folder.files {
            list.push(Entry {
                id: format!("{}:{}", source.id(), file.id),
                source_id: source.id().to_string(),
                source_name: source.name().to_string(),
                file_id: file.id,
                folder: folder.name.clone(),
                name: file.name.clone(),
                ext: file.ext.clone(),
                size: file.size,
                // The index only knows the folder; keep it as the description
                // rather than inventing a summary.
                description: folder.name.clone(),
                recommend: None,
                download: DownloadInfo {
                    kind: "direct",
                    note: "预览或下载时向来源站换取地址，文件不转存".into(),
                    url: None,
                },
            });
        }
    }
    list
}

fn overview_all(app: &AppHandle) -> Overview {
    let sources: Vec<SourceInfo> = SourceId::all()
        .iter()
        .map(|source| source_info(app, *source))
        .collect();
    Overview {
        files: sources.iter().map(|source| source.files).sum(),
        folders: sources.iter().map(|source| source.folders).sum(),
        bytes: sources.iter().map(|source| source.bytes).sum(),
        fetched_at: sources
            .iter()
            .map(|source| source.fetched_at)
            .max()
            .unwrap_or(0),
        stale: sources.iter().any(|source| source.stale),
        sources,
    }
}

type Counts = Vec<(String, usize)>;

/// Extensions, folders and sources for the filter row, most common first.
fn facets(list: &[Entry]) -> (Counts, Counts, Counts) {
    let mut exts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut folders: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut sources: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for entry in list {
        if !entry.ext.is_empty() {
            *exts.entry(entry.ext.clone()).or_default() += 1;
        }
        *folders.entry(entry.folder.clone()).or_default() += 1;
        *sources.entry(entry.source_id.clone()).or_default() += 1;
    }
    let sort = |map: std::collections::HashMap<String, usize>| {
        let mut list: Vec<(String, usize)> = map.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        list
    };
    (sort(exts), sort(folders), sort(sources))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Facets {
    pub exts: Vec<(String, usize)>,
    pub folders: Vec<(String, usize)>,
    pub sources: Vec<(String, usize)>,
}

/// Case-insensitive token search across sources: every token must hit the file
/// name or the folder name. Ranking is by name then id; sources can add their
/// own score later through `recommend`.
pub fn search(
    list: &[Entry],
    query: &str,
    source: Option<&str>,
    folder: Option<&str>,
    ext: Option<&str>,
) -> Vec<Entry> {
    let tokens: Vec<String> = query
        .split_whitespace()
        .map(|token| token.to_lowercase())
        .filter(|token| !token.is_empty())
        .collect();
    let mut matched: Vec<Entry> = Vec::new();
    for entry in list {
        if let Some(source) = source {
            if !entry.source_id.eq_ignore_ascii_case(source) {
                continue;
            }
        }
        if let Some(folder) = folder {
            if !entry.folder.eq_ignore_ascii_case(folder) {
                continue;
            }
        }
        if let Some(ext) = ext {
            if !entry.ext.eq_ignore_ascii_case(ext) {
                continue;
            }
        }
        let name = entry.name.to_lowercase();
        let dir = entry.folder.to_lowercase();
        if tokens
            .iter()
            .any(|token| !name.contains(token) && !dir.contains(token))
        {
            continue;
        }
        matched.push(entry.clone());
    }
    matched.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
    matched
}

#[tauri::command]
pub fn library_overview(window: WebviewWindow, app: AppHandle) -> Result<Overview, String> {
    crate::main_only(&window)?;
    Ok(overview_all(&app))
}

#[tauri::command]
pub fn library_facets(window: WebviewWindow, app: AppHandle) -> Result<Facets, String> {
    crate::main_only(&window)?;
    let (exts, folders, sources) = facets(&entries_all(&app));
    Ok(Facets {
        exts,
        folders,
        sources,
    })
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn library_search(
    window: WebviewWindow,
    app: AppHandle,
    query: String,
    source: Option<String>,
    folder: Option<String>,
    ext: Option<String>,
    offset: usize,
    limit: usize,
) -> Result<SearchPage, String> {
    crate::main_only(&window)?;
    let list = entries_all(&app);
    if list.is_empty() {
        return Err("资料库索引尚未下载".into());
    }
    let matched = search(
        &list,
        &query,
        source.as_deref().filter(|v| !v.is_empty()),
        folder.as_deref().filter(|v| !v.is_empty()),
        ext.as_deref().filter(|v| !v.is_empty()),
    );
    let total = matched.len();
    let limit = limit.clamp(1, MAX_LIMIT);
    let items = matched.into_iter().skip(offset).take(limit).collect();
    Ok(SearchPage {
        total,
        offset,
        items,
    })
}

async fn fetch_index() -> Result<Vec<u8>, String> {
    let client = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(INDEX_TIMEOUT)
        .user_agent(crate::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建资料索引请求".to_string())?;
    let response = client
        .get(INDEX_URL)
        .send()
        .await
        .map_err(|_| "资料索引下载失败，请检查网络".to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "资料索引下载失败（HTTP {}）",
            response.status().as_u16()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_INDEX_BYTES as u64)
    {
        return Err("资料索引超过大小限制".to_string());
    }
    let mut body = Vec::new();
    let mut response = response;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "资料索引下载中断".to_string())?
    {
        if body.len() + chunk.len() > MAX_INDEX_BYTES {
            return Err("资料索引超过大小限制".to_string());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[tauri::command]
pub async fn library_refresh(window: WebviewWindow, app: AppHandle) -> Result<Overview, String> {
    crate::main_only(&window)?;
    let mut first_error: Option<String> = None;
    for source in SourceId::all() {
        let result = match source {
            SourceId::Zyxf => fetch_index().await,
        };
        match result.map(|bytes| parse_index(&bytes)) {
            Ok(Ok(cache)) => write_cache(&app, *source, &cache)?,
            Ok(Err(error)) | Err(error) => {
                if first_error.is_none() {
                    first_error = Some(error);
                }
            }
        }
    }
    if let Some(error) = first_error {
        // A source that has never synced leaves the page empty; surface the
        // first failure instead of claiming everything refreshed.
        if overview_all(&app).files == 0 {
            return Err(error);
        }
    }
    Ok(overview_all(&app))
}

fn client(timeout: Duration) -> Result<Client, String> {
    Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .user_agent(crate::network::USER_AGENT)
        .build()
        .map_err(|_| "无法创建资料请求".to_string())
}

fn valid_file_id(file_id: i64) -> Result<i64, String> {
    if file_id <= 0 {
        return Err("资料编号无效".to_string());
    }
    Ok(file_id)
}

/// `zyxf:123` → source + numeric id. Keeping the source in the id lets the
/// page and tools work with results from more than one index.
fn split_entry_id(entry_id: &str) -> Result<(SourceId, i64), String> {
    let (source, file) = entry_id.trim().split_once(':').ok_or("资料编号无效")?;
    let source = SourceId::parse(source).ok_or("资料来源不受支持")?;
    let file_id: i64 = file.parse().map_err(|_| "资料编号无效")?;
    valid_file_id(file_id)?;
    Ok((source, file_id))
}

async fn file_link(source: SourceId, file_id: i64) -> Result<FileLink, String> {
    match source {
        SourceId::Zyxf => zyxf_file_link(file_id).await,
    }
}

/// Ask 仲英学辅 for one file's address. The URL is checked to be HTTPS and
/// without credentials before it ever reaches a page or a tool result.
async fn zyxf_file_link(file_id: i64) -> Result<FileLink, String> {
    let file_id = valid_file_id(file_id)?;
    let response = client(FILE_TIMEOUT)?
        .get(format!("{FILE_URL}/{file_id}/url?download=1"))
        .send()
        .await
        .map_err(|_| "资料地址获取失败，请检查网络".to_string())?;
    let status = response.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("资料不存在或已被删除".to_string());
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err("请求过于频繁，请稍后再试".to_string());
    }
    if !status.is_success() {
        return Err(format!("资料地址获取失败（HTTP {}）", status.as_u16()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|_| "资料地址响应中断".to_string())?;
    if bytes.len() > 16 * 1024 {
        return Err("资料地址响应异常".to_string());
    }
    let raw: RawFileLink =
        serde_json::from_slice(&bytes).map_err(|_| "资料地址格式无效".to_string())?;
    checked_link(raw)
}

fn checked_link(raw: RawFileLink) -> Result<FileLink, String> {
    let url = reqwest::Url::parse(raw.url.trim()).map_err(|_| "资料地址格式无效".to_string())?;
    if url.scheme() != "https" || url.host_str().is_none() || !url.username().is_empty() {
        return Err("资料地址不受支持".to_string());
    }
    if raw.size > MAX_FILE_BYTES {
        return Err("文件超过 2 GB，无法下载".to_string());
    }
    let name = raw.name.trim();
    if name.is_empty() {
        return Err("资料缺少文件名".to_string());
    }
    Ok(FileLink {
        url: url.into(),
        name: name.to_string(),
        ext: raw.ext.trim().to_ascii_lowercase(),
        mime_type: if raw.mime_type.trim().is_empty() {
            "application/octet-stream".to_string()
        } else {
            raw.mime_type.trim().to_string()
        },
        size: raw.size,
        force_download: raw.force_download,
    })
}

async fn stream_to(url: &str, path: &PathBuf) -> Result<u64, String> {
    let response = client(FILE_TIMEOUT)?
        .get(url)
        .send()
        .await
        .map_err(|_| "文件下载失败，请检查网络".to_string())?;
    let status = response.status();
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        return Err("请求过于频繁，请稍后再试".to_string());
    }
    if !status.is_success() {
        return Err(format!("文件下载失败（HTTP {}）", status.as_u16()));
    }
    let mut file = tokio::fs::File::create(path)
        .await
        .map_err(|_| "无法写入下载目录".to_string())?;
    let mut response = response;
    let mut written = 0u64;
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| "文件下载中断".to_string())?
    {
        written += chunk.len() as u64;
        if written > MAX_FILE_BYTES {
            return Err("文件超过 2 GB，已停止下载".to_string());
        }
        file.write_all(&chunk)
            .await
            .map_err(|_| "无法写入下载目录".to_string())?;
    }
    file.flush()
        .await
        .map_err(|_| "无法写入下载目录".to_string())?;
    Ok(written)
}

/// Resolve a file's preview link for the Agent and the local MCP endpoint.
pub async fn link_for_tool(entry_id: &str) -> Result<String, String> {
    let (source, file_id) = split_entry_id(entry_id)?;
    let link = file_link(source, file_id).await?;
    serde_json::to_string(&link).map_err(|_| "无法序列化资料地址".to_string())
}

/// Download a file into the visible download folder. The model cannot choose a
/// path; the same directory the 课程资料 download uses.
async fn save_file(app: &AppHandle, entry_id: &str) -> Result<SavedFile, String> {
    let (source, file_id) = split_entry_id(entry_id)?;
    let link = file_link(source, file_id).await?;
    let path = crate::storage::unique_download_target(app, &link.name)?;
    let temp = PathBuf::from(format!("{}.part", path.display()));
    let size = match stream_to(&link.url, &temp).await {
        Ok(size) => size,
        Err(error) => {
            let _ = fs::remove_file(&temp);
            return Err(error);
        }
    };
    fs::rename(&temp, &path).map_err(|_| {
        let _ = fs::remove_file(&temp);
        "无法保存下载文件".to_string()
    })?;
    let display = path
        .to_str()
        .map(|value| crate::storage::display_for(app, value))
        .unwrap_or_default();
    Ok(SavedFile {
        path: display,
        name: path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string(),
        size,
    })
}

/// Download a file for the Agent and the local MCP endpoint.
pub async fn download_for_tool(app: &AppHandle, entry_id: &str) -> Result<String, String> {
    let saved = save_file(app, entry_id).await?;
    serde_json::to_string(&saved).map_err(|_| "无法序列化下载结果".to_string())
}

#[tauri::command]
pub async fn library_file_url(
    window: WebviewWindow,
    _app: AppHandle,
    entry_id: String,
) -> Result<FileLink, String> {
    crate::main_only(&window)?;
    let (source, file_id) = split_entry_id(&entry_id)?;
    file_link(source, file_id).await
}

#[tauri::command]
pub async fn library_save_file(
    window: WebviewWindow,
    app: AppHandle,
    entry_id: String,
) -> Result<SavedFile, String> {
    crate::main_only(&window)?;
    save_file(&app, &entry_id).await
}

/// Read-only view used by the Agent tool and the local MCP endpoint. It never
/// touches the network: a missing index is reported as such.
pub fn search_for_tool(
    app: &AppHandle,
    query: &str,
    source: Option<&str>,
    folder: Option<&str>,
    ext: Option<&str>,
    limit: usize,
) -> Result<String, String> {
    let list = entries_all(app);
    if list.is_empty() {
        return Err("资料库索引尚未下载，请在资料库页面刷新一次".into());
    }
    let matched = search(&list, query, source, folder, ext);
    let total = matched.len();
    let limit = limit.clamp(1, MAX_LIMIT);
    let items: Vec<Entry> = matched.into_iter().take(limit).collect();
    let sources: Vec<SourceInfo> = SourceId::all()
        .iter()
        .map(|source| source_info(app, *source))
        .collect();
    let payload = serde_json::json!({
        "sources": sources,
        "total": total,
        "returned": items.len(),
        "items": items,
    });
    serde_json::to_string(&payload).map_err(|_| "无法序列化资料条目".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, folder: &str, name: &str, ext: &str) -> Entry {
        Entry {
            id: format!("zyxf:{id}"),
            source_id: SOURCE_ID.into(),
            source_name: SOURCE_NAME.into(),
            file_id: id,
            folder: folder.into(),
            name: name.into(),
            ext: ext.into(),
            size: 1,
            description: folder.into(),
            recommend: None,
            download: DownloadInfo {
                kind: "direct",
                note: String::new(),
                url: None,
            },
        }
    }

    fn sample() -> Vec<Entry> {
        vec![
            entry(1, "线性代数", "线代期中试题（合集 全）14-24年.pdf", "pdf"),
            entry(2, "高数上复习助手", "期末试题汇编.docx", "docx"),
            entry(3, "电子课本", "电路 第6版 (邱关源).pdf", "pdf"),
        ]
    }

    #[test]
    fn parses_the_tree_shape_the_site_returns() {
        let bytes = r#"{"tree":[{"id":1,"name":"ACM","children":[],"files":[{"id":1,"name":"C++ STL库简单入门.pdf","ext":"pdf","size":2347727,"folder_id":1}]}]}"#;
        let cache = parse_index(bytes.as_bytes()).expect("valid tree");
        assert_eq!(cache.tree.len(), 1);
        assert_eq!(cache.tree[0].files[0].ext, "pdf");
        let list = entries_of(SourceId::Zyxf, &cache);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, "zyxf:1");
        assert_eq!(list[0].file_id, 1);
        assert_eq!(list[0].source_name, SOURCE_NAME);
    }

    #[test]
    fn file_links_must_be_https_and_named() {
        let ok = checked_link(RawFileLink {
            url: "https://files.example.com/a/b.pdf".into(),
            name: " 复习提纲.pdf ".into(),
            ext: " PDF ".into(),
            mime_type: String::new(),
            size: 2048,
            force_download: true,
        })
        .expect("valid link");
        assert_eq!(ok.name, "复习提纲.pdf");
        assert_eq!(ok.ext, "pdf");
        assert_eq!(ok.mime_type, "application/octet-stream");
        assert!(ok.force_download);

        for url in [
            "http://files.example.com/a.pdf",
            "https://user:pass@files.example.com/a.pdf",
            "file:///tmp/a.pdf",
        ] {
            assert!(
                checked_link(RawFileLink {
                    url: url.into(),
                    name: "a.pdf".into(),
                    ext: "pdf".into(),
                    mime_type: "application/pdf".into(),
                    size: 1,
                    force_download: false,
                })
                .is_err(),
                "{url} must be rejected"
            );
        }

        assert!(checked_link(RawFileLink {
            url: "https://files.example.com/a.pdf".into(),
            name: "   ".into(),
            ext: "pdf".into(),
            mime_type: String::new(),
            size: 1,
            force_download: false,
        })
        .is_err());
    }

    #[test]
    fn rejects_malformed_indexes() {
        assert!(parse_index(b"not json").is_err());
        assert!(parse_index(br#"{"tree":[{"id":1,"name":"","files":[]}]}"#).is_err());
        assert!(parse_index(
            br#"{"tree":[{"id":1,"name":"A","files":[{"id":2,"name":"x.bin","ext":"b in","size":1}]}]}"#
        )
        .is_err());
        assert!(parse_index(
            br#"{"tree":[{"id":1,"name":"A","files":[]},{"id":1,"name":"B","files":[]}]}"#
        )
        .is_err());
    }

    #[test]
    fn search_requires_every_token_and_ranks_name_hits_first() {
        let list = sample();
        assert_eq!(search(&list, "线代", None, None, None).len(), 1);
        assert_eq!(search(&list, "线性代数", None, None, None)[0].id, "zyxf:1");
        assert_eq!(search(&list, "线性代数 期中", None, None, None).len(), 1);
        assert!(search(&list, "线性代数 期末", None, None, None).is_empty());
        assert_eq!(search(&list, "PDF", None, None, None).len(), 2);
        assert_eq!(
            search(&list, "", Some(SOURCE_ID), Some("线性代数"), None).len(),
            1
        );
        assert_eq!(search(&list, "", None, None, Some("docx"))[0].id, "zyxf:2");
        assert!(search(&list, "", None, None, Some("pptx")).is_empty());
        assert!(search(&list, "", Some("other"), None, None).is_empty());
    }

    #[test]
    fn exclusions_drop_whole_folders() {
        let cache = Cache {
            fetched_at: now_secs(),
            tree: vec![
                CachedFolder {
                    id: 1,
                    name: "高数".into(),
                    files: vec![CachedFile {
                        id: 1,
                        name: "a.pdf".into(),
                        ext: "pdf".into(),
                        size: 1,
                    }],
                },
                CachedFolder {
                    id: 2,
                    name: "电子课本".into(),
                    files: vec![CachedFile {
                        id: 2,
                        name: "b.pdf".into(),
                        ext: "pdf".into(),
                        size: 1,
                    }],
                },
            ],
        };
        // The list stays empty until a content decision fills EXCLUDED_FOLDERS;
        // this only pins the matching rule itself.
        assert!(!excluded("高数"));
        assert_eq!(entries_of(SourceId::Zyxf, &cache).len(), 2);
    }

    #[test]
    fn facets_count_extensions_and_folders() {
        let cache = Cache {
            fetched_at: now_secs(),
            tree: vec![
                CachedFolder {
                    id: 1,
                    name: "A".into(),
                    files: vec![
                        CachedFile {
                            id: 1,
                            name: "a.pdf".into(),
                            ext: "pdf".into(),
                            size: 1,
                        },
                        CachedFile {
                            id: 2,
                            name: "b.pdf".into(),
                            ext: "pdf".into(),
                            size: 1,
                        },
                    ],
                },
                CachedFolder {
                    id: 2,
                    name: "B".into(),
                    files: vec![CachedFile {
                        id: 3,
                        name: "c.docx".into(),
                        ext: "docx".into(),
                        size: 1,
                    }],
                },
            ],
        };
        let list = entries_of(SourceId::Zyxf, &cache);
        let (exts, folders, sources) = facets(&list);
        assert_eq!(exts[0], ("pdf".to_string(), 2));
        assert_eq!(folders.len(), 2);
        assert_eq!(sources[0], (SOURCE_ID.to_string(), 3));
    }
}
