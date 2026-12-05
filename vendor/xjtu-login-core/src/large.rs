//! 大文件分片上传。
//!
//! 思源对单个文件有类型上限（压缩包 2 GB），且上传接口不支持 Content-Range 拼装。
//! 这里用通用做法：把文件按固定大小切片，每片装进一个**合法 tar**（服务端按内容
//! 校验类型，纯字节改名会被拒绝），配合一份 JSON 清单，下载时再合并。
//!
//! 还原方式不依赖本库：`tar xf 文件.part001.tar` 解开所有片，再 `cat` 拼接即可。

use crate::api::lms::LmsApi;
use crate::error::{Error, Result};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use tokio::io::AsyncReadExt;

/// 默认分片大小：256 MB。单片 tar 远低于 2 GB 上限，内存占用也可控。
pub const DEFAULT_CHUNK_SIZE: usize = 256 * 1024 * 1024;

/// 把一个本地文件分片上传，返回清单内容。
///
/// `parent_id` 为 0 表示根目录；`name` 为原始文件名（含扩展名）。
pub async fn upload_large_file(
    api: &LmsApi<'_>,
    parent_id: u64,
    name: &str,
    path: &Path,
    chunk_size: usize,
) -> Result<Value> {
    let chunk_size = chunk_size.max(1);
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|error| Error::Network(format!("无法打开待上传文件：{error}")))?;

    let mut parts = Vec::new();
    let mut whole = Sha256::new();
    let mut total: u64 = 0;
    let mut index = 0usize;

    loop {
        let mut buffer = vec![0u8; chunk_size];
        let mut filled = 0usize;
        while filled < chunk_size {
            let read = file
                .read(&mut buffer[filled..])
                .await
                .map_err(|error| Error::Network(format!("读取文件失败：{error}")))?;
            if read == 0 {
                break;
            }
            filled += read;
        }
        if filled == 0 {
            break;
        }

        index += 1;
        let chunk = &buffer[..filled];
        whole.update(chunk);
        let part_name = format!("{name}.part{index:03}.tar");
        let archive = tar_with(&format!("part{index:03}"), chunk)?;
        api.upload(parent_id, &part_name, archive, "application/x-tar")
            .await?;
        total += filled as u64;
        parts.push(json!({
            "name": part_name,
            "size": filled,
            "sha256": hex(&Sha256::digest(chunk)),
        }));
    }

    if parts.is_empty() {
        return Err(Error::Unexpected("文件为空，没有可上传的分片".into()));
    }

    let manifest = json!({
        "original": name,
        "size": total,
        "chunkSize": chunk_size,
        "parts": parts,
        "sha256": hex(&whole.finalize()),
        "format": "tar-parts",
        "version": 1,
    });
    let manifest_name = format!("{name}.manifest.txt");
    let bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|_| Error::Unexpected("无法编码清单".into()))?;
    api.upload(parent_id, &manifest_name, bytes, "text/plain")
        .await?;
    Ok(manifest)
}

/// 生成只含一个条目的合法 tar。
fn tar_with(entry: &str, data: &[u8]) -> Result<Vec<u8>> {
    let mut output = Vec::with_capacity(data.len() + 2048);
    {
        let mut builder = tar::Builder::new(&mut output);
        let mut header = tar::Header::new_gnu();
        header.set_size(data.len() as u64);
        header.set_mode(0o644);
        header.set_mtime(0);
        header.set_cksum();
        builder
            .append_data(&mut header, entry, data)
            .map_err(|error| Error::Unexpected(format!("无法生成 tar 分片：{error}")))?;
        builder
            .finish()
            .map_err(|error| Error::Unexpected(format!("无法生成 tar 分片：{error}")))?;
    }
    Ok(output)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
