//! 思源网盘的本地虚拟目录层。
//!
//! 思源只支持「整文件上传 / 重命名 / 删除」，没有跨文件夹移动，也没有真正
//! 的目录对象。WebDAV 需要一棵稳定的目录树，所以这里在本地维护一份索引：
//! 每个节点记住自己的虚拟父节点和远端 upload id。移动只改本地父子关系，
//! 远端文件仍留在原文件夹里，用户看到的是虚拟树。
//!
//! 刷新时按远端 upload id 对齐：已知节点保留虚拟位置（移动不会丢），新出现
//! 的远端条目按它所在的远端文件夹挂到对应的虚拟节点下，远端已删除的节点
//! 从索引里移除。

use super::lms_drive::{remote_children, DriveItem};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use xjtu_login_core::api::lms::LmsApi;

pub(crate) const ROOT: &str = "root";
const MAX_NODES: usize = 5000;
const MAX_DEPTH: usize = 32;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VfsNode {
    pub id: String,
    /// 虚拟父节点；根目录的子节点为 [`ROOT`]。
    pub parent: String,
    pub name: String,
    /// `folder` 或 `file`。
    pub kind: String,
    /// 远端文件夹 id，或文件的 upload id。
    pub remote_id: u64,
    /// 条目在思源里实际所在的文件夹；虚拟移动不会改变它。
    #[serde(default)]
    pub remote_parent: u64,
    pub size: u64,
    pub modified: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Vfs {
    pub version: u32,
    /// 学号；账号变化时整棵索引重建，避免把别人的远端 id 挂进来。
    pub account: String,
    pub updated_at: Option<String>,
    pub nodes: Vec<VfsNode>,
}

#[derive(Clone, Debug)]
pub(crate) struct RemoteEntry {
    /// 条目在思源里实际所在的文件夹 id。
    pub parent: u64,
    pub item: DriveItem,
}

impl Vfs {
    pub(crate) fn new(account: String) -> Self {
        Self {
            version: 1,
            account,
            updated_at: None,
            nodes: Vec::new(),
        }
    }

    pub(crate) fn node(&self, id: &str) -> Option<&VfsNode> {
        self.nodes.iter().find(|node| node.id == id)
    }

    pub(crate) fn node_mut(&mut self, id: &str) -> Option<&mut VfsNode> {
        self.nodes.iter_mut().find(|node| node.id == id)
    }

    pub(crate) fn by_remote(&self, remote_id: u64) -> Option<&VfsNode> {
        self.nodes.iter().find(|node| node.remote_id == remote_id)
    }

    pub(crate) fn children(&self, parent: &str) -> Vec<&VfsNode> {
        let mut items: Vec<&VfsNode> = self
            .nodes
            .iter()
            .filter(|node| node.parent == parent)
            .collect();
        items.sort_by(|left, right| {
            let left_folder = left.kind == "folder";
            let right_folder = right.kind == "folder";
            right_folder
                .cmp(&left_folder)
                .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
        });
        items
    }

    pub(crate) fn child(&self, parent: &str, name: &str) -> Option<&VfsNode> {
        self.nodes
            .iter()
            .find(|node| node.parent == parent && node.name == name)
    }

    /// 按路径段解析；空路径返回 `None`（调用方把它当作根目录）。
    pub(crate) fn resolve(&self, segments: &[String]) -> Option<&VfsNode> {
        let mut parent = ROOT;
        let mut current: Option<&VfsNode> = None;
        for segment in segments {
            let node = self.child(parent, segment)?;
            parent = &node.id;
            current = Some(node);
        }
        current
    }

    pub(crate) fn insert(&mut self, mut node: VfsNode) -> VfsNode {
        if node.id.is_empty() {
            node.id = uuid::Uuid::new_v4().simple().to_string();
        }
        self.nodes.push(node.clone());
        node
    }

    pub(crate) fn folder_node(
        &self,
        parent: &str,
        name: &str,
        remote_id: u64,
        remote_parent: u64,
    ) -> VfsNode {
        VfsNode {
            id: uuid::Uuid::new_v4().simple().to_string(),
            parent: parent.to_string(),
            name: name.to_string(),
            kind: "folder".into(),
            remote_id,
            remote_parent,
            size: 0,
            modified: None,
        }
    }

    /// 删除节点及其全部后代，返回被删除的节点（含自身）。
    pub(crate) fn remove_subtree(&mut self, id: &str) -> Vec<VfsNode> {
        let mut doomed: HashSet<String> = HashSet::from([id.to_string()]);
        loop {
            let mut grew = false;
            for node in &self.nodes {
                if !doomed.contains(&node.id) && doomed.contains(&node.parent) {
                    doomed.insert(node.id.clone());
                    grew = true;
                }
            }
            if !grew {
                break;
            }
        }
        let (removed, kept): (Vec<_>, Vec<_>) = self
            .nodes
            .iter()
            .cloned()
            .partition(|node| doomed.contains(&node.id));
        self.nodes = kept;
        removed
    }

    /// 把一次远端扫描结果合并进索引。
    ///
    /// 返回 (新增, 移除) 数量，方便界面显示同步结果。
    pub(crate) fn merge(&mut self, remote: &[RemoteEntry]) -> (usize, usize) {
        let remote_ids: HashSet<u64> = remote.iter().map(|entry| entry.item.id).collect();

        // 远端已消失的节点先移除；它们的子树也一起移除。
        let stale: Vec<String> = self
            .nodes
            .iter()
            .filter(|node| node.remote_id > 0 && !remote_ids.contains(&node.remote_id))
            .map(|node| node.id.clone())
            .collect();
        let mut removed = 0usize;
        for id in stale {
            // 前面的删除可能已经带走了这个节点。
            if self.node(&id).is_some() {
                removed += self.remove_subtree(&id).len();
            }
        }

        // 远端文件夹 id → 虚拟节点 id；已存在的保留虚拟位置。
        let mut folders: HashMap<u64, String> = self
            .nodes
            .iter()
            .filter(|node| node.kind == "folder")
            .map(|node| (node.remote_id, node.id.clone()))
            .collect();

        let mut added = 0usize;
        for entry in remote {
            if self.nodes.len() >= MAX_NODES {
                break;
            }
            let item = &entry.item;
            let parent = if entry.parent == 0 {
                ROOT.to_string()
            } else {
                match folders.get(&entry.parent) {
                    Some(id) => id.clone(),
                    // 父文件夹在本次扫描里理应先出现；缺失时退回根目录，
                    // 至少不让文件丢出索引。
                    None => ROOT.to_string(),
                }
            };
            let existing = self.by_remote(item.id).map(|node| node.id.clone());
            if let Some(existing) = existing {
                if let Some(node) = self.node_mut(&existing) {
                    node.size = item.size;
                    node.modified = item.updated_at.clone().or_else(|| item.created_at.clone());
                }
                if item.is_folder {
                    folders.insert(item.id, existing);
                }
                continue;
            }
            let node = VfsNode {
                id: uuid::Uuid::new_v4().simple().to_string(),
                parent: parent.clone(),
                name: sanitize_name(&item.name),
                kind: if item.is_folder {
                    "folder"
                } else if item.kind == "chunked" {
                    "chunked"
                } else {
                    "file"
                }
                .into(),
                remote_id: item.id,
                remote_parent: entry.parent,
                size: item.size,
                modified: item.updated_at.clone().or_else(|| item.created_at.clone()),
            };
            if item.is_folder {
                folders.insert(item.id, node.id.clone());
            }
            self.nodes.push(node);
            added += 1;
        }
        (added, removed)
    }
}

/// 远端条目名里的 `/` 不可能来自思源；保险起见替换掉，避免虚拟路径分叉。
pub(crate) fn sanitize_name(raw: &str) -> String {
    let name: String = raw
        .chars()
        .map(|ch| if ch == '/' || ch == '\0' { '_' } else { ch })
        .collect();
    let trimmed = name.trim();
    if trimmed.is_empty() {
        "未命名".into()
    } else {
        trimmed.to_string()
    }
}

/// 广度优先扫描远端目录树，父节点排在子节点之前。
pub(crate) async fn scan(api: &LmsApi<'_>, root: u64) -> xjtu_login_core::Result<Vec<RemoteEntry>> {
    let mut queue: VecDeque<(u64, usize)> = VecDeque::from([(root, 0)]);
    let mut seen: HashSet<u64> = HashSet::new();
    let mut entries = Vec::new();
    while let Some((parent, depth)) = queue.pop_front() {
        if !seen.insert(parent) || entries.len() >= MAX_NODES {
            continue;
        }
        let items = remote_children(api, parent).await?;
        // 分片上传会留下 `<原名>.partNNN.tar` 和 `<原名>.manifest.txt`。
        // 扫描时按清单归并成一个虚拟文件，避免根目录被分片污染。
        let mut consumed: HashSet<String> = HashSet::new();
        let mut grouped: Vec<DriveItem> = Vec::new();
        for item in &items {
            if item.is_folder || !item.name.ends_with(".manifest.txt") {
                continue;
            }
            let Ok(bytes) = api.download(item.id).await else {
                continue;
            };
            let Ok(manifest) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
                continue;
            };
            let Some(original) = manifest.get("original").and_then(|v| v.as_str()) else {
                continue;
            };
            consumed.insert(item.name.clone());
            if let Some(parts) = manifest.get("parts").and_then(|v| v.as_array()) {
                for part in parts {
                    if let Some(name) = part.get("name").and_then(|v| v.as_str()) {
                        consumed.insert(name.to_string());
                    }
                }
            }
            grouped.push(DriveItem {
                id: item.id,
                name: original.to_string(),
                is_folder: false,
                size: manifest
                    .get("size")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(item.size),
                created_at: item.created_at.clone(),
                updated_at: item.updated_at.clone(),
                parent_id: Some(parent),
                references: None,
                kind: "chunked".into(),
                extension: String::new(),
            });
        }
        for item in items {
            if consumed.contains(&item.name) {
                continue;
            }
            if item.is_folder && depth < MAX_DEPTH {
                queue.push_back((item.id, depth + 1));
            }
            entries.push(RemoteEntry { parent, item });
            if entries.len() >= MAX_NODES {
                break;
            }
        }
        for item in grouped {
            entries.push(RemoteEntry { parent, item });
            if entries.len() >= MAX_NODES {
                break;
            }
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: u64, parent_name: &str, folder: bool) -> DriveItem {
        DriveItem {
            id,
            name: parent_name.to_string(),
            is_folder: folder,
            size: if folder { 0 } else { 42 },
            created_at: Some("2026-12-01T10:00:00Z".into()),
            updated_at: None,
            parent_id: None,
            references: None,
            kind: if folder { "folder" } else { "text" }.into(),
            extension: String::new(),
        }
    }

    fn remote(parent: u64, item: DriveItem) -> RemoteEntry {
        RemoteEntry { parent, item }
    }

    #[test]
    fn merge_keeps_a_moved_node_in_its_virtual_folder() {
        let mut vfs = Vfs::new("2244113205".into());
        let scan1 = vec![
            remote(0, item(10, "资料", true)),
            remote(0, item(20, "报告.txt", false)),
            remote(10, item(30, "图.png", false)),
        ];
        vfs.merge(&scan1);
        let moved = vfs.by_remote(20).unwrap().id.clone();
        vfs.node_mut(&moved).unwrap().parent = vfs.by_remote(10).unwrap().id.clone();

        // 第二轮远端结构不变，虚拟移动必须保留。
        let (added, removed) = vfs.merge(&scan1);
        assert_eq!((added, removed), (0, 0));
        assert_eq!(
            vfs.by_remote(20).unwrap().parent,
            vfs.by_remote(10).unwrap().id
        );

        // 远端删除后节点和子树一起消失。
        let scan2 = vec![remote(0, item(20, "报告.txt", false))];
        let (_, removed) = vfs.merge(&scan2);
        assert!(removed >= 2);
        assert!(vfs.by_remote(10).is_none());
        assert!(vfs.by_remote(30).is_none());
        assert!(vfs.by_remote(20).is_some());
    }

    #[test]
    fn resolve_walks_names_under_root() {
        let mut vfs = Vfs::new("x".into());
        vfs.merge(&[
            remote(0, item(1, "课程", true)),
            remote(1, item(2, "实验.pdf", false)),
        ]);
        assert_eq!(vfs.resolve(&[]), None);
        assert_eq!(vfs.resolve(&["课程".into()]).unwrap().remote_id, 1);
        assert_eq!(
            vfs.resolve(&["课程".into(), "实验.pdf".into()])
                .unwrap()
                .remote_id,
            2
        );
        assert!(vfs.resolve(&["不存在".into()]).is_none());
    }

    #[test]
    fn remove_subtree_drops_descendants_only() {
        let mut vfs = Vfs::new("x".into());
        vfs.merge(&[
            remote(0, item(1, "A", true)),
            remote(1, item(2, "B", true)),
            remote(0, item(3, "C", false)),
        ]);
        let a = vfs.by_remote(1).unwrap().id.clone();
        assert_eq!(vfs.remove_subtree(&a).len(), 2);
        assert!(vfs.by_remote(3).is_some());
    }

    #[test]
    fn names_with_slashes_do_not_create_paths() {
        assert_eq!(sanitize_name("a/b"), "a_b");
        assert_eq!(sanitize_name("  "), "未命名");
    }
}
