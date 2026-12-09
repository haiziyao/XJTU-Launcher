//! 工作台：用户自己的文件夹，加上应用侧的少量元数据。
//!
//! The folder tree on disk is the source of truth: semester folders contain
//! course folders, course folders carry a hidden `.xjtu-course.json` marker so
//! a folder that the user renamed is still the same course, and everything
//! else is a plain folder the user may create in Finder. `index.json` only
//! keeps per-file extras (assignment binding, tags, note); a file that is not
//! in it is still shown.

mod storage;
#[cfg(test)]
mod tests;

use storage::*;
pub use storage::{path_of, validate_name};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
    sync::Mutex,
    time::{SystemTime, UNIX_EPOCH},
};

/// Files whose course cannot be recovered from the old index start here.
pub const UNFILED: &str = "未归类";
/// Hidden course marker; the folder name is the user's custom alias.
pub const MARKER: &str = ".xjtu-course.json";
pub const MAX_FILE: u64 = 4 * 1024 * 1024 * 1024;
const VERSION: u32 = 2;
pub(super) const MAX_DEPTH: usize = 6;
const MAX_NODES: usize = 20_000;
pub(super) const MAX_NAME: usize = 120;
pub(super) const MAX_NOTE: usize = 2_000;
pub(super) const MAX_TAGS: usize = 8;
pub(super) const MAX_TAG: usize = 32;
const MAX_META: u64 = 4 * 1024 * 1024;

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CourseMeta {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub code: String,
    /// Stable course number (`subject_code`); the folder is matched on it so a
    /// rename or a new LMS id in another semester keeps the same folder.
    #[serde(default)]
    pub subject_code: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub term: String,
}

impl CourseMeta {
    fn key(&self) -> String {
        if !self.subject_code.is_empty() {
            self.subject_code.clone()
        } else if !self.code.is_empty() {
            self.code.clone()
        } else {
            format!("id:{}", self.id)
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    pub path: String,
    pub name: String,
    pub parent: String,
    /// `term`, `course` or `folder`.
    pub kind: String,
    pub course: Option<CourseMeta>,
    /// Files directly inside, and folders directly inside.
    pub files: usize,
    pub folders: usize,
    pub modified: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileNode {
    pub path: String,
    pub name: String,
    pub folder: String,
    pub size: u64,
    pub modified: i64,
    pub course: Option<CourseMeta>,
    pub assignment: String,
    pub activity_id: Option<u64>,
    pub tags: Vec<String>,
    pub note: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BindingInput {
    #[serde(default)]
    pub assignment: String,
    #[serde(default)]
    pub activity_id: Option<u64>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportOutcome {
    pub path: String,
    pub file: Option<FileNode>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub error: Option<String>,
}

/// Result of copying a submitted homework into its course folder. Archival is
/// best effort: one bad file must not discard the others.
#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveReport {
    pub files: Vec<ArchiveEntry>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveEntry {
    pub path: String,
    pub name: String,
    /// False when an identical file was already in the folder.
    pub copied: bool,
}

#[derive(Debug, Default, Deserialize, Serialize)]
pub(super) struct Index {
    version: u32,
    #[serde(default)]
    files: HashMap<String, FileMeta>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct FileMeta {
    #[serde(default)]
    assignment: String,
    #[serde(default)]
    activity_id: Option<u64>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    note: String,
    #[serde(default)]
    added_at: i64,
}

/// A stable, path-safe directory name for one campus account.
pub fn owner_key(account_id: &str) -> String {
    uuid::Uuid::parse_str(account_id)
        .map(|id| id.to_string())
        .unwrap_or_else(|_| hex(&Sha256::digest(account_id.as_bytes())))
}

pub fn root(workspace: &Path, account_id: &str) -> PathBuf {
    workspace.join(owner_key(account_id))
}

/// Read the folder tree below the workspace root. Hidden folders and symlinks
/// are skipped; a marker turns a folder into a course, and a folder holding a
/// course turns into a semester.
pub fn tree(root: &Path) -> Result<Vec<FolderNode>, String> {
    migrate(root)?;
    let mut nodes = Vec::new();
    walk(root, root, 0, &mut nodes)?;
    nodes.sort_by(|left, right| {
        left.parent
            .cmp(&right.parent)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(nodes)
}

fn walk(root: &Path, dir: &Path, depth: usize, nodes: &mut Vec<FolderNode>) -> Result<(), String> {
    if depth >= MAX_DEPTH {
        return Ok(());
    }
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("无法读取工作台文件夹".into()),
    };
    let mut children: Vec<(String, PathBuf, fs::Metadata)> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_symlink() {
            continue;
        }
        let path = entry.path();
        match fs::metadata(&path) {
            Ok(metadata) if metadata.is_dir() => children.push((name, path, metadata)),
            _ => {}
        }
    }
    children.sort_by(|left, right| left.0.cmp(&right.0));
    for (name, path, metadata) in children {
        if nodes.len() >= MAX_NODES {
            return Err("工作台文件夹数量已达上限".into());
        }
        let (files, folders) = direct_counts(&path);
        let course = read_marker(&path);
        let kind = if course.is_some() {
            "course"
        } else if has_course(&path, 0) {
            "term"
        } else {
            "folder"
        };
        nodes.push(FolderNode {
            path: relative(root, &path)?,
            name,
            parent: relative(root, path.parent().unwrap_or(root)).unwrap_or_default(),
            kind: kind.to_string(),
            course,
            files,
            folders,
            modified: modified(&metadata),
        });
        walk(root, &path, depth + 1, nodes)?;
    }
    Ok(())
}

fn direct_counts(dir: &Path) -> (usize, usize) {
    let mut files = 0;
    let mut folders = 0;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.')
                || entry
                    .file_type()
                    .map(|kind| kind.is_symlink())
                    .unwrap_or(false)
            {
                continue;
            }
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                folders += 1;
            } else {
                files += 1;
            }
        }
    }
    (files, folders)
}

fn has_course(dir: &Path, depth: usize) -> bool {
    if depth > MAX_DEPTH {
        return false;
    }
    if read_marker(dir).is_some() {
        return true;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_string();
        !name.starts_with('.')
            && entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
            && has_course(&entry.path(), depth + 1)
    })
}

/// Files directly in one folder, merged with the per-file extras.
pub fn files(root: &Path, folder: &str) -> Result<Vec<FileNode>, String> {
    migrate(root)?;
    let dir = path_of(root, folder)?;
    if !dir.is_dir() {
        return Err("文件夹不存在".into());
    }
    let index = load_index(root)?;
    let course = course_of(root, folder)?;
    let entries = fs::read_dir(&dir).map_err(|_| "无法读取文件夹")?;
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || entry
                .file_type()
                .map(|kind| kind.is_symlink())
                .unwrap_or(false)
        {
            continue;
        }
        let metadata = match entry.metadata() {
            Ok(metadata) if metadata.is_file() => metadata,
            _ => continue,
        };
        let relative = join_rel(folder, &name);
        let meta = index.files.get(&relative).cloned().unwrap_or_default();
        files.push(FileNode {
            path: relative,
            name,
            folder: folder.to_string(),
            size: metadata.len(),
            modified: modified(&metadata),
            course: course.clone(),
            assignment: meta.assignment,
            activity_id: meta.activity_id,
            tags: meta.tags,
            note: meta.note,
        });
    }
    files.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| left.name.cmp(&right.name))
    });
    Ok(files)
}

/// Nearest course marker at or above `folder`.
pub fn course_of(root: &Path, folder: &str) -> Result<Option<CourseMeta>, String> {
    let mut current = path_of(root, folder)?;
    loop {
        if let Some(course) = read_marker(&current) {
            return Ok(Some(course));
        }
        if current == root || !current.pop() {
            return Ok(None);
        }
    }
}

pub fn create_folder(root: &Path, parent: &str, name: &str) -> Result<FolderNode, String> {
    let name = name.trim();
    validate_name(name)?;
    let parent_path = path_of(root, parent)?;
    if !parent_path.is_dir() {
        return Err("上级文件夹不存在".into());
    }
    let target = parent_path.join(name);
    if target.exists() {
        return Err("同名文件夹已存在".into());
    }
    fs::create_dir(&target).map_err(|_| "无法创建文件夹")?;
    let metadata = fs::metadata(&target).map_err(|_| "无法读取新文件夹")?;
    let (files, folders) = direct_counts(&target);
    Ok(FolderNode {
        path: join_rel(parent, name),
        name: name.to_string(),
        parent: parent.to_string(),
        kind: "folder".into(),
        course: None,
        files,
        folders,
        modified: modified(&metadata),
    })
}

/// Copy picked files into a folder, keeping the original names. A name that is
/// already taken gets ` (2)`, so two photos called `IMG_1.jpg` both survive.
pub fn import_files(
    root: &Path,
    folder: &str,
    paths: &[String],
    lock: &Mutex<()>,
) -> Vec<ImportOutcome> {
    paths
        .iter()
        .map(|path| {
            let source = PathBuf::from(path);
            match import_one(root, folder, &source, lock) {
                Ok(file) => ImportOutcome {
                    path: path.clone(),
                    file: Some(file),
                    error: None,
                },
                Err(error) => ImportOutcome {
                    path: path.clone(),
                    file: None,
                    error: Some(error),
                },
            }
        })
        .collect()
}

/// Validate a source file without copying it. Used by both the real import and
/// the preview the Agent shows before it is allowed to copy anything.
fn source_file(source: &Path) -> Result<(String, u64), String> {
    if !source.is_absolute() {
        return Err("请选择有效的本地文件".into());
    }
    let metadata = fs::metadata(source).map_err(|_| "无法读取所选文件".to_string())?;
    if !metadata.is_file() {
        return Err("只能添加文件，不能添加文件夹".into());
    }
    if metadata.len() > MAX_FILE {
        return Err(format!(
            "单个文件不能超过 {} GB",
            MAX_FILE / 1024 / 1024 / 1024
        ));
    }
    let name = source
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("文件名不是有效的 UTF-8")?
        .trim()
        .to_string();
    validate_name(&name)?;
    Ok((name, metadata.len()))
}

/// Check every picked file and the target folder without copying anything.
pub fn preview_import(
    root: &Path,
    folder: &str,
    paths: &[String],
) -> Result<Vec<ImportPreview>, String> {
    let dir = path_of(root, folder)?;
    if !dir.is_dir() {
        return Err("文件夹不存在".into());
    }
    Ok(paths
        .iter()
        .map(|path| {
            let source = PathBuf::from(path);
            match source_file(&source) {
                Ok((name, size)) => ImportPreview {
                    path: path.clone(),
                    name,
                    size,
                    error: None,
                },
                Err(error) => ImportPreview {
                    path: path.clone(),
                    name: source
                        .file_name()
                        .and_then(|value| value.to_str())
                        .unwrap_or_default()
                        .to_string(),
                    size: 0,
                    error: Some(error),
                },
            }
        })
        .collect())
}

fn import_one(
    root: &Path,
    folder: &str,
    source: &Path,
    lock: &Mutex<()>,
) -> Result<FileNode, String> {
    let (name, _) = source_file(source)?;
    let dir = path_of(root, folder)?;
    if !dir.is_dir() {
        return Err("文件夹不存在".into());
    }
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (target, name) = unique_target(&dir, &name);
    fs::copy(source, &target).map_err(|_| "无法复制文件")?;
    let metadata = fs::metadata(&target).map_err(|_| "无法读取本地副本")?;
    let relative = join_rel(folder, &name);
    let mut index = load_index(root)?;
    index.files.insert(
        relative.clone(),
        FileMeta {
            added_at: now_ms(),
            ..FileMeta::default()
        },
    );
    save_index(root, &index)?;
    Ok(FileNode {
        path: relative,
        name,
        folder: folder.to_string(),
        size: metadata.len(),
        modified: modified(&metadata),
        course: course_of(root, folder)?,
        assignment: String::new(),
        activity_id: None,
        tags: Vec::new(),
        note: String::new(),
    })
}

fn unique_target(dir: &Path, name: &str) -> (PathBuf, String) {
    let target = dir.join(name);
    if !target.exists() {
        return (target, name.to_string());
    }
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or(name);
    let extension = path.extension().and_then(|value| value.to_str());
    for index in 2..10_000 {
        let candidate = match extension {
            Some(extension) => format!("{stem} ({index}).{extension}"),
            None => format!("{stem} ({index})"),
        };
        let target = dir.join(&candidate);
        if !target.exists() {
            return (target, candidate);
        }
    }
    (dir.join(name), name.to_string())
}

/// Check a binding without writing it, so a preview can show the same errors
/// the real save would hit.
pub fn validate_binding(root: &Path, relative: &str, input: &BindingInput) -> Result<(), String> {
    let path = path_of(root, relative)?;
    if !path.is_file() {
        return Err("文件不存在，可能已在访达中移动".into());
    }
    validate_text(input.assignment.trim(), MAX_NAME, "作业")?;
    validate_text(input.note.trim(), MAX_NOTE, "备注")?;
    if let Some(id) = input.activity_id {
        if !(1..=9_999_999_999).contains(&id) {
            return Err("作业编号无效".into());
        }
    }
    normalize_tags(input.tags.clone())?;
    if input.activity_id.is_some() && course_of(root, &parent_of(relative))?.is_none() {
        return Err("绑定作业前，先把文件放进课程文件夹".into());
    }
    Ok(())
}

pub fn set_binding(
    root: &Path,
    relative: &str,
    input: BindingInput,
    lock: &Mutex<()>,
) -> Result<FileNode, String> {
    validate_binding(root, relative, &input)?;
    let assignment = input.assignment.trim();
    let tags = normalize_tags(input.tags)?;
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut index = load_index(root)?;
    let meta = index.files.entry(relative.to_string()).or_default();
    meta.assignment = assignment.to_string();
    meta.activity_id = input.activity_id;
    meta.tags = tags.clone();
    meta.note = input.note.trim().to_string();
    save_index(root, &index)?;
    file_node(root, relative)
}

/// One file's metadata, including whatever extras the index holds for it.
pub fn file(root: &Path, relative: &str) -> Result<FileNode, String> {
    migrate(root)?;
    file_node(root, relative)
}

fn file_node(root: &Path, relative: &str) -> Result<FileNode, String> {
    let path = path_of(root, relative)?;
    if !path.is_file() {
        return Err("文件不存在，可能已在访达中移动".into());
    }
    let folder = parent_of(relative);
    let index = load_index(root)?;
    let meta = index.files.get(relative).cloned().unwrap_or_default();
    let metadata = fs::metadata(&path).map_err(|_| "无法读取文件")?;
    Ok(FileNode {
        path: relative.to_string(),
        name: path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_string(),
        folder: folder.clone(),
        size: metadata.len(),
        modified: modified(&metadata),
        course: course_of(root, &folder)?,
        assignment: meta.assignment,
        activity_id: meta.activity_id,
        tags: meta.tags,
        note: meta.note,
    })
}

/// Bind a file to an assignment without touching the user's tags or note.
/// Automatic archiving uses this so re-submitting a file never erases what the
/// user wrote about it.
pub fn bind_assignment(
    root: &Path,
    relative: &str,
    activity: u64,
    assignment: &str,
    lock: &Mutex<()>,
) -> Result<FileNode, String> {
    let path = path_of(root, relative)?;
    if !path.is_file() {
        return Err("文件不存在，可能已在访达中移动".into());
    }
    let assignment = assignment.trim();
    validate_text(assignment, MAX_NAME, "作业")?;
    if !(1..=9_999_999_999).contains(&activity) {
        return Err("作业编号无效".into());
    }
    if course_of(root, &parent_of(relative))?.is_none() {
        return Err("绑定作业前，先把文件放进课程文件夹".into());
    }
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut index = load_index(root)?;
    let meta = index.files.entry(relative.to_string()).or_default();
    meta.assignment = assignment.to_string();
    meta.activity_id = Some(activity);
    save_index(root, &index)?;
    file_node(root, relative)
}

/// Search every folder below the workspace root by file name, assignment,
/// tag, note or folder path. Results are newest first.
pub fn search(root: &Path, query: &str, limit: usize) -> Result<Vec<FileNode>, String> {
    migrate(root)?;
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        return Err("请提供搜索关键词".into());
    }
    let mut folders: Vec<String> = vec![String::new()];
    folders.extend(tree(root)?.into_iter().map(|node| node.path));
    let mut matches = Vec::new();
    for folder in folders {
        for file in files(root, &folder)? {
            let haystack = format!(
                "{} {} {} {} {}",
                file.name,
                file.assignment,
                file.note,
                file.tags.join(" "),
                file.folder
            )
            .to_lowercase();
            if haystack.contains(&needle) {
                matches.push(file);
            }
        }
    }
    matches.sort_by(|left, right| {
        right
            .modified
            .cmp(&left.modified)
            .then_with(|| left.name.cmp(&right.name))
    });
    matches.truncate(limit.clamp(1, 200));
    Ok(matches)
}

pub fn delete_file(root: &Path, relative: &str, lock: &Mutex<()>) -> Result<(), String> {
    let path = path_of(root, relative)?;
    if !path.is_file() {
        return Err("文件不存在，可能已在访达中移动".into());
    }
    let _guard = lock.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    fs::remove_file(&path).map_err(|_| "无法删除文件，请检查文件权限")?;
    let mut index = load_index(root)?;
    if index.files.remove(relative).is_some() {
        save_index(root, &index)?;
    }
    Ok(())
}

/// Copy submitted files into a course folder and bind them to the assignment.
/// A file that is already inside the workspace is bound where it is; a file
/// with identical content already in the folder is reused instead of copied.
/// Nothing here is fatal: failures are reported as warnings.
pub fn archive_files(
    root: &Path,
    folder: &str,
    paths: &[String],
    activity: u64,
    assignment: &str,
    lock: &Mutex<()>,
) -> ArchiveReport {
    let mut report = ArchiveReport::default();
    for path in paths {
        let source = PathBuf::from(path);
        let label = source
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(path)
            .to_string();
        match archive_one(root, folder, &source, activity, assignment, lock) {
            Ok(entry) => report.files.push(entry),
            Err(error) => report.warnings.push(format!("{label}：{error}")),
        }
    }
    report
}

fn archive_one(
    root: &Path,
    folder: &str,
    source: &Path,
    activity: u64,
    assignment: &str,
    lock: &Mutex<()>,
) -> Result<ArchiveEntry, String> {
    // Already in a course folder of this workspace: bind in place, no copy.
    if let Some(relative) = relative_inside(root, source) {
        if course_of(root, &parent_of(&relative))?.is_some() {
            let file = bind_assignment(root, &relative, activity, assignment, lock)?;
            return Ok(ArchiveEntry {
                path: file.path,
                name: file.name,
                copied: false,
            });
        }
    }
    source_file(source)?;
    let dir = path_of(root, folder)?;
    if !dir.is_dir() {
        return Err("课程文件夹不存在".into());
    }
    let (relative, copied) = match identical_in(&dir, source)? {
        Some(name) => (join_rel(folder, &name), false),
        None => {
            let file = import_one(root, folder, source, lock)?;
            (file.path, true)
        }
    };
    let file = bind_assignment(root, &relative, activity, assignment, lock)?;
    Ok(ArchiveEntry {
        path: file.path,
        name: file.name,
        copied,
    })
}

/// The path relative to the workspace root when `path` is inside it. Both
/// sides are canonicalized, so a symlink cannot pretend to be elsewhere.
fn relative_inside(root: &Path, path: &Path) -> Option<String> {
    let root = fs::canonicalize(root).ok()?;
    let path = fs::canonicalize(path).ok()?;
    let relative = path.strip_prefix(&root).ok()?;
    let mut parts = Vec::new();
    for component in relative.components() {
        match component {
            Component::Normal(part) => {
                let part = part.to_str()?;
                if part.starts_with('.') {
                    return None;
                }
                parts.push(part.to_string());
            }
            _ => return None,
        }
    }
    Some(parts.join("/"))
}

/// Name of a file directly inside `dir` with the same size and content as
/// `source`. Hashing only same-size files keeps the scan cheap.
fn identical_in(dir: &Path, source: &Path) -> Result<Option<String>, String> {
    let size = fs::metadata(source).map_err(|_| "无法读取所选文件")?.len();
    let digest = digest_of(source)?;
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Err("无法读取文件夹".into()),
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.')
            || entry
                .file_type()
                .map(|kind| kind.is_symlink())
                .unwrap_or(false)
        {
            continue;
        }
        match entry.metadata() {
            Ok(metadata) if metadata.is_file() && metadata.len() == size => {}
            _ => continue,
        }
        if digest_of(&entry.path()).is_ok_and(|other| other == digest) {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

fn digest_of(path: &Path) -> Result<[u8; 32], String> {
    use std::io::Read;
    let mut file = fs::File::open(path).map_err(|_| "无法读取所选文件")?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer).map_err(|_| "无法读取所选文件")?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher.finalize().into())
}

pub fn absolute(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = path_of(root, relative)?;
    if !path.is_file() {
        return Err("文件不存在，可能已在访达中移动".into());
    }
    Ok(path)
}

pub fn folder_absolute(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let path = path_of(root, relative)?;
    if !path.is_dir() {
        return Err("文件夹不存在".into());
    }
    Ok(path)
}

/// Create the semester/course folder for one synced course, or find the folder
/// the user already has. The folder name is never changed: renaming it in
/// Finder is how the user customises a course name.
pub fn ensure_course_folder(
    root: &Path,
    term: &str,
    course: &CourseMeta,
) -> Result<String, String> {
    validate_name(term)?;
    let term_dir = root.join(term);
    if !term_dir.is_dir() {
        fs::create_dir_all(&term_dir).map_err(|_| "无法创建学期文件夹")?;
    }
    // A course already filed under this semester wins, by stable course number.
    if let Some(existing) = find_course(&term_dir, course)? {
        let mut meta = read_marker(&existing).unwrap_or_else(|| course.clone());
        meta.id = course.id;
        meta.code = course.code.clone();
        meta.subject_code = course.subject_code.clone();
        meta.term = course.term.clone();
        // Keep the original LMS name even if the user renamed the folder.
        meta.name = course.name.clone();
        write_marker(&existing, &meta)?;
        return relative(root, &existing);
    }
    // The user may have moved the folder into another semester by hand; that
    // move wins over the synced term, and no second folder is created.
    if let Some((path, _)) = course_folders(root)?
        .into_iter()
        .find(|(_, meta)| meta.key() == course.key())
    {
        if let Ok(dir) = path_of(root, &path) {
            let mut meta = read_marker(&dir).unwrap_or_else(|| course.clone());
            meta.id = course.id;
            meta.code = course.code.clone();
            meta.subject_code = course.subject_code.clone();
            meta.name = course.name.clone();
            write_marker(&dir, &meta)?;
        }
        return Ok(path);
    }
    let name = unique_folder_name(&term_dir, &course.name);
    let dir = term_dir.join(&name);
    fs::create_dir(&dir).map_err(|_| "无法创建课程文件夹")?;
    let mut meta = course.clone();
    meta.term = term.to_string();
    if let Err(error) = write_marker(&dir, &meta) {
        let _ = fs::remove_dir(&dir);
        return Err(error);
    }
    relative(root, &dir)
}

/// All course folders under the whole workspace, for matching synced courses
/// that were moved to another semester by hand.
pub fn course_folders(root: &Path) -> Result<Vec<(String, CourseMeta)>, String> {
    let mut found = Vec::new();
    for node in tree(root)? {
        if let Some(course) = node.course {
            found.push((node.path, course));
        }
    }
    Ok(found)
}
