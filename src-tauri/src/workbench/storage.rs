use super::*;

pub(super) fn find_course(term_dir: &Path, course: &CourseMeta) -> Result<Option<PathBuf>, String> {
    let entries = match fs::read_dir(term_dir) {
        Ok(entries) => entries,
        Err(_) => return Ok(None),
    };
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
            continue;
        }
        if let Some(meta) = read_marker(&entry.path()) {
            if meta.key() == course.key() {
                return Ok(Some(entry.path()));
            }
        }
    }
    Ok(None)
}

pub(super) fn unique_folder_name(dir: &Path, name: &str) -> String {
    let safe = sanitize(name);
    if !dir.join(&safe).exists() {
        return safe;
    }
    for index in 2..10_000 {
        let candidate = format!("{safe} ({index})");
        if !dir.join(&candidate).exists() {
            return candidate;
        }
    }
    safe
}

pub(super) fn sanitize(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|value| match value {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            value if value.is_control() => '_',
            value => value,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.').trim();
    let limited: String = trimmed.chars().take(MAX_NAME).collect();
    if limited.is_empty() {
        "课程".to_string()
    } else {
        limited
    }
}

pub(super) fn read_marker(dir: &Path) -> Option<CourseMeta> {
    let bytes = fs::read(dir.join(MARKER)).ok()?;
    if bytes.len() as u64 > MAX_META {
        return None;
    }
    let meta: CourseMeta = serde_json::from_slice(&bytes).ok()?;
    if meta.name.is_empty() && meta.id == 0 {
        return None;
    }
    Some(meta)
}

pub(super) fn write_marker(dir: &Path, meta: &CourseMeta) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(meta).map_err(|_| "无法编码课程标记")?;
    let temp = dir.join(format!(".{MARKER}.{}.tmp", uuid::Uuid::new_v4().simple()));
    fs::write(&temp, bytes).map_err(|_| "无法写入课程标记")?;
    if fs::rename(&temp, dir.join(MARKER)).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("无法写入课程标记".into());
    }
    Ok(())
}

pub(super) fn load_index(root: &Path) -> Result<Index, String> {
    let path = root.join("index.json");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Index {
                version: VERSION,
                files: HashMap::new(),
            })
        }
        Err(_) => return Err("无法读取工作台索引".into()),
    };
    let index: Index = serde_json::from_slice(&bytes).map_err(|_| "工作台索引损坏")?;
    if index.version != VERSION {
        return Err("工作台索引版本不受支持".into());
    }
    Ok(index)
}

pub(super) fn save_index(root: &Path, index: &Index) -> Result<(), String> {
    fs::create_dir_all(root).map_err(|_| "无法创建工作台目录")?;
    let bytes = serde_json::to_vec_pretty(index).map_err(|_| "无法编码工作台索引")?;
    let temp = root.join(format!(".index-{}.tmp", uuid::Uuid::new_v4().simple()));
    fs::write(&temp, &bytes).map_err(|_| "无法写入工作台索引")?;
    if fs::rename(&temp, root.join("index.json")).is_err() {
        let _ = fs::remove_file(&temp);
        return Err("无法写入工作台索引".into());
    }
    Ok(())
}

/// Version 1 kept hashed copies under `files/` and described them with ids.
/// Move each file to its original name under `未归类/` so nothing is hidden,
/// then keep only the extras. A failed move aborts the whole conversion.
pub(super) fn migrate(root: &Path) -> Result<(), String> {
    let path = root.join("index.json");
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(_) => return Err("无法读取工作台索引".into()),
    };
    let value: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| "工作台索引损坏")?;
    if value.get("version").and_then(|value| value.as_u64()) != Some(1) {
        return Ok(());
    }
    let entries = value
        .get("entries")
        .and_then(|value| value.as_array())
        .cloned()
        .unwrap_or_default();
    let unfiled = root.join(UNFILED);
    fs::create_dir_all(&unfiled).map_err(|_| "无法创建未归类文件夹")?;
    let mut files = HashMap::new();
    for entry in entries {
        let Some(id) = entry.get("id").and_then(|value| value.as_str()) else {
            continue;
        };
        let name = entry
            .get("name")
            .and_then(|value| value.as_str())
            .unwrap_or("未命名")
            .trim();
        let stored = entry
            .get("storedName")
            .or_else(|| entry.get("stored_name"))
            .and_then(|value| value.as_str())
            .unwrap_or("");
        if name.is_empty() || !valid_stored_name(stored) {
            continue;
        }
        let source = root.join("files").join(stored);
        let target = unfiled.join(name);
        if source.is_file() {
            move_verified(&source, &target)?;
        }
        files.insert(
            join_rel(UNFILED, name),
            FileMeta {
                assignment: entry
                    .get("assignment")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_string(),
                activity_id: entry.get("activityId").and_then(|value| value.as_u64()),
                tags: entry
                    .get("tags")
                    .and_then(|value| value.as_array())
                    .map(|tags| {
                        tags.iter()
                            .filter_map(|tag| tag.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default(),
                note: entry
                    .get("note")
                    .and_then(|value| value.as_str())
                    .unwrap_or_default()
                    .to_string(),
                added_at: entry
                    .get("addedAt")
                    .and_then(|value| value.as_i64())
                    .unwrap_or(0),
            },
        );
        let _ = id;
    }
    save_index(
        root,
        &Index {
            version: VERSION,
            files,
        },
    )?;
    let _ = fs::remove_dir(root.join("files"));
    Ok(())
}

pub(super) fn move_verified(source: &Path, target: &Path) -> Result<(), String> {
    let size = fs::metadata(source).map_err(|_| "无法读取旧文件")?.len();
    let target = if target.exists() {
        let dir = target.parent().unwrap_or(Path::new("."));
        let name = target
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("file");
        unique_target(dir, name).0
    } else {
        target.to_path_buf()
    };
    fs::rename(source, &target).map_err(|_| "无法迁移旧文件")?;
    let moved = fs::metadata(&target).map_err(|_| "迁移后找不到文件")?;
    if moved.len() != size {
        return Err("迁移文件大小不一致".into());
    }
    Ok(())
}

pub(super) fn valid_stored_name(name: &str) -> bool {
    !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && Path::new(name).file_name().and_then(|value| value.to_str()) == Some(name)
}

/// Resolve a UI path (`学期/课程/文件.pdf`) inside the workspace root. Absolute
/// paths, `..` and hidden components are refused, so a tampered path cannot
/// escape the folder the user chose.
pub fn path_of(root: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.trim().is_empty() {
        return Ok(root.to_path_buf());
    }
    let path = Path::new(relative);
    if path.is_absolute() {
        return Err("路径无效".into());
    }
    let mut out = root.to_path_buf();
    for component in path.components() {
        match component {
            Component::Normal(part) => {
                let part = part.to_str().ok_or("路径不是有效的 UTF-8")?;
                if part.starts_with('.') {
                    return Err("路径无效".into());
                }
                out.push(part);
            }
            _ => return Err("路径无效".into()),
        }
    }
    Ok(out)
}

pub(super) fn relative(root: &Path, path: &Path) -> Result<String, String> {
    let stripped = path.strip_prefix(root).map_err(|_| "路径无效")?;
    let parts: Vec<String> = stripped
        .components()
        .map(|component| component.as_os_str().to_string_lossy().to_string())
        .collect();
    Ok(parts.join("/"))
}

pub(super) fn join_rel(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_string()
    } else {
        format!("{folder}/{name}")
    }
}

pub(super) fn parent_of(relative: &str) -> String {
    relative
        .rsplit_once('/')
        .map(|(parent, _)| parent.to_string())
        .unwrap_or_default()
}

pub fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("名称不能为空".into());
    }
    if name.starts_with('.') {
        return Err("名称不能以点开头".into());
    }
    if name.contains('/') || name.contains('\\') {
        return Err("名称不能包含斜杠".into());
    }
    validate_text(name, MAX_NAME, "名称")
}

pub(super) fn validate_text(value: &str, max: usize, label: &str) -> Result<(), String> {
    if value.chars().any(char::is_control) {
        return Err(format!("{label}不能包含控制字符"));
    }
    if value.chars().count() > max {
        return Err(format!("{label}不能超过 {max} 个字符"));
    }
    Ok(())
}

pub(super) fn normalize_tags(tags: Vec<String>) -> Result<Vec<String>, String> {
    let mut unique: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim();
        if tag.is_empty() {
            continue;
        }
        validate_text(tag, MAX_TAG, "标签")?;
        if !unique.iter().any(|item| item == tag) {
            unique.push(tag.to_string());
        }
    }
    if unique.len() > MAX_TAGS {
        return Err(format!("最多 {MAX_TAGS} 个标签"));
    }
    Ok(unique)
}

pub(super) fn modified(metadata: &fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub(super) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
