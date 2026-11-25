# Team Work Mock API（讨论稿）

状态：**未实现**。用于确定前端与 ApiHub 的契约；路径、字段和权限都可以改。

## 基础

- Base：`https://api.xjtu-launcher.cn/api/team`
- Auth：`Authorization: Bearer <ApiHub accessToken>`；401 时回到社区登录。
- 不传校园 Cookie、不传 SYXT 令牌；Team Work 只使用社区身份。
- 错误：`{ "error": "说明" }`，HTTP 4xx/5xx；写操作失败不自动重试。
- 时间：ISO 8601；日期字段用 `YYYY-MM-DD`。
- 分页暂不做：单团队实验量小，先一次返回；以后可加 `cursor`。

## 0. 组织

```http
GET /organizations
```

```json
[{
  "id": "org_jxt",
  "name": "JXT 实验组",
  "role": "leader",
  "memberCount": 5,
  "experimentCount": 16,
  "fileCount": 51,
  "storage": { "kind": "syxt-media", "leaderToken": "active", "lastSyncAt": "2026-11-25T10:00:00+08:00" }
}]
```

- 用户没有组织时返回 `[]`，前端显示空状态。
- 只有一个组织时前端仍显示确认页。
- 角色：`leader | editor | viewer`；成员管理暂不在本插件做。

## 1. 项目

```http
GET /projects/current
```

```json
{
  "id": "proj_01",
  "name": "高性能氧化锌压敏电阻的配方与老化特性研究",
  "intro": "围绕高电位梯度避雷器用氧化锌压敏电阻……",
  "progressSteps": ["配方设计", "样片制备", "电性能测试", "直流老化", "湿热老化", "结题报告"],
  "currentStep": 3,
  "stats": { "experiments": 12, "addedThisWeek": 2, "pendingTodos": 3, "members": 5, "attachments": 2 }
}
```

```http
PATCH /projects/current
{ "name"?: string, "intro"?: string, "progressSteps"?: string[], "currentStep"?: number }
```

## 2. 成员 / 教师

```http
GET /projects/current/people
```

```json
{
  "members": [{ "id": "m1", "name": "林清", "className": "电气 2022", "studentNo": "…", "phone": "…", "role": "owner" }],
  "advisors": [{ "id": "a1", "name": "王教授", "contact": "…" }]
}
```

只读；成员维护沿用 ApiHub/团队管理，不在本插件里编辑。

## 3. 项目说明 / 附件

```http
GET  /projects/current/sections
POST /projects/current/sections            { title, content, sortOrder }
PUT  /projects/current/sections/{id}        { title, content, sortOrder }
DELETE /projects/current/sections/{id}

GET  /projects/current/attachments
POST /projects/current/attachments          { fileId, name, size }
DELETE /projects/current/attachments/{id}
```

附件记录引用文件 id，不直接存对象存储地址。

## 4. 实验

```http
GET /projects/current/experiments?tagIds=t1,t2&q=老化
```

```json
[{
  "id": "e12", "title": "第 3 组样片直流老化实验记录",
  "recorder": "林清", "date": "2026-11-18",
  "summary": "在 85℃、1 mA 恒流条件下……",
  "tags": [{ "id": "t3", "name": "测试", "color": "#1f6fe5" }],
  "updatedAt": "2026-11-24T10:20:00+08:00"
}]
```

```http
POST /projects/current/experiments          { title, recorder, date, summary, tagIds }
GET  /projects/current/experiments/{id}
PUT  /projects/current/experiments/{id}      { title, recorder, date, summary, tagIds, bodyMarkdown, bodyNoteId? }
DELETE /projects/current/experiments/{id}
```

详情返回：

```json
{
  "id": "e12", "title": "…", "recorder": "林清", "date": "2026-11-18",
  "summary": "…", "tags": [], "bodyMarkdown": "## 一、实验目的\n…",
  "bodyNoteId": "n12",
  "notes": [{ "id": "n13", "content": "…", "createdAt": "…" }],
  "images": [{ "id": "i1", "fileId": "f1", "sortOrder": 0 }],
  "updatedAt": "…"
}
```

## 5. 补充笔记 / 图片

```http
POST   /projects/current/experiments/{id}/notes              { content }
PUT    /projects/current/experiments/{id}/notes/{noteId}      { content }
DELETE /projects/current/experiments/{id}/notes/{noteId}

POST   /projects/current/experiments/{id}/images             { fileId, sortOrder? }
DELETE /projects/current/experiments/{id}/images/{imageId}
```

## 6. 标签

```http
GET    /projects/current/tags
POST   /projects/current/tags            { name, color }
DELETE /projects/current/tags/{id}
```

颜色只接受 `#rrggbb`；名称 1–50 字；删除标签同时解除实验关联。

## 7. 待办

```http
GET   /projects/current/todos
POST  /projects/current/todos            { title, level, dueDate, detail }
PATCH /projects/current/todos/{id}       { done?, deletedAt?, title?, level?, dueDate?, detail? }
```

`level`: `critical | high | medium | low`。删除写 `deletedAt`，恢复传 `deletedAt: null`；服务端保留历史。

## 8. 文件（思源 media）

```http
GET   /organizations/{orgId}/files?q=&type=
POST  /organizations/{orgId}/files        multipart/form-data: file
PATCH /organizations/{orgId}/files/{fileId}   { name }
DELETE/organizations/{orgId}/files/{fileId}
GET   /organizations/{orgId}/files/{fileId}/download
```

返回：

```json
{
  "id": "f1", "name": "申请书.pdf", "size": 610732,
  "contentType": "application/pdf", "uploader": "m1",
  "createdAt": "2026-04-12T10:00:00+08:00",
  "source": "syxt-media"
}
```

- 上传、改名、删除：后端用**组织的组长令牌**调用思源 `/api/uploads`、`DELETE /api/uploads/{id}`；令牌加密托管，客户端拿不到。
- 下载：后端解析 `/api/uploads/{id}/blob` 的一次性 media 直链，返回给客户端直接下载；文件流量不经过云端。
- 令牌过期：返回 `409 leader_token_expired`，组长需要重新授权；其他成员只能读或等待。
- 审计：每次写操作记录操作者、组织、文件、时间、结果；学校侧仍显示为组长的操作。
- 单文件 20MB；类型白名单沿用原项目。
- `GET /organizations/{orgId}/storage` 返回令牌状态与最近同步时间，前端显示但不返回令牌。

## 9. 文件（历史草案）

> 下面保留早期对象存储方案，供以后比较；当前选择思源 media + 组长令牌。

```http
POST /files                        multipart/form-data: file
  -> { "id": "f1", "name": "方案.pdf", "size": 2457600, "contentType": "application/pdf" }

GET  /files/{id}                   -> 文件流（预览）
GET  /files/{id}?download=1&name=方案.pdf -> 附件下载
```

- 服务端代理对象存储，客户端不接触密钥/预签名 URL。
- 上传成功后才创建附件/图片记录；记录删除不自动删对象（由服务端清理策略决定）。

## 10. Mock 数据

前端先用固定 fixtures 渲染参考图：

- `fixtures/project.json`
- `fixtures/experiments.json`
- `fixtures/experiment-detail.json`
- `fixtures/todos.json`

等接口确定后再换成真实请求；当前不做本地持久化，也不写数据库。

## 11. 待定

- 组织是多租户还是单项目？当前按 `/organizations/{orgId}` 写；一个组织可有多个项目还是只有一个，需要定。
- 角色：owner/editor/viewer 的权限矩阵；谁可以删除实验和附件。
- 实验正文的存储形态：直接 `bodyMarkdown`，还是保留原项目「正文 note + 补充笔记」的拆分；建议 ApiHub 直接存 Markdown 字段，补充笔记单独表。
- 文件去重、配额、病毒扫描、版权投诉。
