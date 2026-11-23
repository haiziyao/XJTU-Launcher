# 资料库：多来源模型

更新：2026-11-23
状态：**代码已实现，ZH 为第一个来源（仲英学辅），界面待真机验收。**

## 目标

资料库不绑定某一个站点。搜索一次，所有已同步的来源一起返回统一结果；每条结果自己说明来源、描述和获取方式；推荐度字段先保留为空。以后加来源只加一个适配器，不改页面、搜索与 MCP 工具。

## 统一结果

```json
{
  "id": "zyxf:123",
  "sourceId": "zyxf",
  "sourceName": "仲英学辅",
  "fileId": 123,
  "folder": "高数 / 期末复习",
  "name": "高等数学（上）期末复习提纲.pdf",
  "ext": "pdf",
  "size": 2516582,
  "description": "高数 / 期末复习",
  "recommend": null,
  "download": {
    "kind": "direct",
    "note": "预览或下载时向来源站换取地址，文件不转存",
    "url": null
  }
}
```

- `id` 是全局唯一键，格式 `来源:文件编号`；页面与 MCP 都用它，不暴露站内主键含义。
- `description` 只写来源索引里真实存在的描述；没有就退回目录名，不编造摘要。
- `recommend` 预留给来源自己的排序分，目前所有来源都返回 `null`，界面不显示。
- `download.kind` 三种：
  - `direct`：可以换到文件地址并下载（仲英学辅）。
  - `page`：只能打开一个人工页面（例如网盘分享、图书馆书目详情）。
  - `instructions`：没有链接，只说明获取方式（例如只在 QQ 群发放）。

## 搜索

- 大小写不敏感；多个关键词时每个词都必须命中文件名或目录名。
- 排序先按文件名、再按 id；来源以后可以填 `recommend`，届时再改为按推荐度排序。
- 过滤：`source`、`folder`、`ext` 可以叠加；来源与类型筛选来自 `library_facets`。

## 同步与缓存

- 每个来源一份缓存：`~/.xjtu-launcher/cache/library/<source>.json`，24 小时后标记为过期。
- `library_refresh` 逐来源刷新；单个来源失败不影响其它来源，只有全部来源都没有数据时才把错误抛给页面。
- 文件本身不缓存、不镜像；只在用户点预览或下载时按 `id` 换一次地址。

## 新增一个来源

1. 在 `features/library.rs` 的 `SourceId` 增加一个变体，填 `id / name / home / note`。
2. 在 `library_refresh` 的匹配里加该来源的索引拉取与解析；索引只保留元信息。
3. 在 `file_link` 的匹配里实现该来源的解析：
   - 能给直链就返回 `FileLink`；
   - 只能给网页或说明时，在索引阶段把 `download.kind` 设为 `page` / `instructions`，并填 `url` 或 `note`。
4. 如果索引自带描述，在 `entries_of` 里填入；不要为此改搜索函数。
5. 页面与 MCP 不需要改；`library_search` 会自动带上新来源，`library_preview` 会按 id 前缀分派。
6. 需要来源内排序时再填 `recommend`（0–100）；目前统一留空。

## 当前来源：仲英学辅

- 索引：`GET https://zyxf.top/api/folders/tree`，只取目录名、文件名、类型、大小。
- 地址：`GET https://zyxf.top/api/files/{id}/url?download=1`，返回 `url / name / ext / mime_type / size / force_download`。
- 只接受 HTTPS、无账号密码的地址；单文件上限 2 GB。
- 来源站限流：签名地址 60 次/分钟、240 次/小时；429 时提示稍后再试，不自动重试。
- 下载写入可见下载文件夹（`storage::unique_download_target`），先写 `.part` 再改名；失败清理半包。

## MCP

- `library_search`：参数 `query / source / folder / ext / limit`，返回来源清单与统一结果。
- `library_preview`：参数 `entryId`，返回解析后的地址；不落盘。
- `library_download`：参数 `entryId`，写操作，只对 `direct` 有效；结果含保存路径。

## 验收边界

- 自动测试覆盖：索引解析、来源过滤、筛选、地址校验、下载半包清理。
- 未验证：真实文件下载到下载文件夹、429 提示、不同来源的 `page` / `instructions` 展示（目前只有仲英学辅一个来源）。
