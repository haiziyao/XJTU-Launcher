# XJTU-HUB v1 方案（2026-12-05）

XJTU-HUB 是**应用内用户发文章、评论和划线批注**的子页面，与只读的「社区广场」策展内容并列。本文件只定方案，不含实现；参考图与用户同意之前不动代码。

## 0. 已确认的决定

| 事项 | 决定 |
| --- | --- |
| 入口 | 留在社区，不新增一级导航；复用社区统一账号入口 |
| 登录 | 读写都需要社区 JWT；未登录不能读文章 |
| 正文 | Markdown，使用成品编辑器与渲染器 |
| 批注可见性 | 默认公开 |
| 审核 | 先发后审 + 举报 |
| 本轮范围 | 只定方案，不实现 |

## 1. 定位与边界

- 社区广场是**官方策展的只读内容库**；XJTU-HUB 是**用户 UGC**：文章、评论、划线批注。
- 账号只有一套：社区 JWT（学号 + 学籍 token），与现有 `community_auth.rs` / `CommunityLoginView.vue` 完全复用。不引入第二套登录、不做匿名。
- 不做私信、关注、用户主页、P2P、文件互传。2026-10-31 已搁置社区 P2P，本方案不改变该结论。
- 文章是 Markdown 文本 + 图片，不托管附件、压缩包、往年题 PDF 等版权风险内容；发现后走举报下架。
- 阅读行为（谁读了什么、谁划了哪句）只在服务端用于计数与展示，不提供「谁读过」列表；界面上给一句隐私提示。

## 2. 信息架构

一级导航仍是「社区广场」。默认页（六个板块卡片 + 帖子中心卡片 + 我的收藏）新增第八个卡片「XJTU-HUB」，点进去是独立子页面，与「帖子中心」、各板块详情页平级。

```text
社区广场（一级导航）
├─ 默认页           现有：我的收藏 + 七个板块卡片
│  ├─ 社团卡片       → 社团板块详情页
│  ├─ 课程攻略卡片   → 课程攻略板块详情页
│  ├─ 校园生活卡片   → 校园生活板块详情页
│  ├─ 吃货天堂卡片   → 吃货天堂板块详情页
│  ├─ 生涯分享卡片   → 生涯分享板块详情页
│  ├─ 资源站点卡片   → 资源站点页
│  ├─ 帖子中心卡片   → 帖子中心外链索引
│  └─ XJTU-HUB 卡片  → XJTU-HUB（新增）
└─ XJTU-HUB（新增子页面，与帖子中心/板块详情页平级）
   ├─ 文章流        分区 / 搜索 / 排序 / 写文章入口
   ├─ 文章详情      正文 + 右侧「想法」栏 + 评论区
   ├─ 写文章        编辑 / 预览 / 发布
   └─ 我的          我的文章 / 我的评论 / 我的批注
```

未登录进入 XJTU-HUB 任一页面都显示现有左右分栏登录页；登录成功后回到目标页。

## 3. 服务端数据模型

### 3.1 旧表怎么处理

ApiHub 已有 `posts`（`section_id`、`body TEXT`、单层）和 `comments`（只有 `post_id`，无父评论），但没有任何路由在用，`admin/status.rs` 还把「内容审核尚未开放」挂在它们上面。

**建议另起 `community_*` 表，旧表保持不动**，理由：

- 两级评论需要 `root_id` / `reply_to_id`，旧表结构不兼容。
- 文章需要 `MEDIUMTEXT`、标签、封面、计数、状态、版本，ALTER 旧表的改动量不小于新建。
- 旧表没有数据，没有迁移成本；保留它不影响功能，之后单独决定删除。

### 3.2 新表

沿用现有命名与类型约定（`BIGINT` 自增、`VARCHAR(16) ascii` 学号、`DATETIME(6)`、逻辑删除）。所有表 `utf8mb4`。

**`community_article`**

| 列 | 类型 | 说明 |
| --- | --- | --- |
| `id` | BIGINT PK | |
| `author_id` | VARCHAR(16) | 学号，FK `user.stu_id` |
| `title` | VARCHAR(120) | |
| `summary` | VARCHAR(300) | 列表摘要，发布时从正文截取或手填 |
| `body_md` | MEDIUMTEXT | Markdown 原文 |
| `category` | VARCHAR(24) | 分区 id |
| `tags` | JSON | 最多 5 个 |
| `cover_url` | VARCHAR(512) NULL | |
| `status` | TINYINT | 1 已发布 / 2 管理员隐藏 / 3 作者删除 |
| `version` | INT | 默认 1，P1 起用于编辑 |
| `view_count` / `like_count` / `comment_count` / `annotation_count` | INT | 冗余计数 |
| `created_at` / `updated_at` / `published_at` | DATETIME(6) | |

索引：`(category, id)`、`(author_id, id)`、`(status, published_at)`。

**`community_comment`**

| 列 | 类型 | 说明 |
| --- | --- | --- |
| `id` | BIGINT PK | |
| `article_id` | BIGINT | |
| `root_id` | BIGINT NULL | NULL = 根评论；回复时指向根评论 |
| `reply_to_id` | BIGINT NULL | 被回复的评论，用于显示「回复 @某某」 |
| `author_id` | VARCHAR(16) | |
| `body` | VARCHAR(2000) | 纯文本，不支持 Markdown |
| `like_count` | INT | |
| `status` | TINYINT | 1 正常 / 2 隐藏 / 3 删除 |
| `created_at` | DATETIME(6) | |

两级上限在服务端强制：回复一条楼中楼时，`root_id` 取它的 `root_id`，`reply_to_id` 取它本身，不允许出现第三层。索引 `(article_id, root_id, id)`、`(root_id, id)`。

**`community_highlight`（划线段，按区间去重）**

| 列 | 类型 | 说明 |
| --- | --- | --- |
| `id` | BIGINT PK | |
| `article_id` | BIGINT | |
| `block_index` | INT | 正文第几个顶层块（从 0 开始） |
| `start_offset` / `end_offset` | INT | 该块 `textContent` 内的字符偏移 |
| `quote` | TEXT | 被划的原文，重锚点用 |
| `prefix` / `suffix` | VARCHAR(64) | 前后各 32 字，重锚点用 |
| `created_at` | DATETIME(6) | |

唯一键 `(article_id, block_index, start_offset, end_offset)`。同一区间多人划线共用一行，人数与「谁划的」放下一张表。

**`community_highlight_user`**

`highlight_id` + `user_id`，主键联合，`created_at`。用于「N 人划线」与「我的划线」。

**`community_annotation`**

| 列 | 类型 | 说明 |
| --- | --- | --- |
| `id` | BIGINT PK | |
| `highlight_id` | BIGINT | |
| `article_id` | BIGINT | 冗余，方便一次拉整页批注 |
| `author_id` | VARCHAR(16) | |
| `body` | VARCHAR(1000) | 纯文本 |
| `status` | TINYINT | 1 正常 / 2 隐藏 / 3 删除 |
| `created_at` | DATETIME(6) | |

**`community_like`**：`target_type`（1 文章 / 2 评论 / 3 批注）、`target_id`、`user_id`、`created_at`，联合主键。

**`community_report`**：`target_type`、`target_id`、`reporter_id`、`reason_code`、`detail VARCHAR(500)`、`status`（0 待处理 / 1 已处理 / 2 驳回）、`created_at`、`handled_at`、`handled_by`。

**`community_notification`**（P1）：`user_id`、`type`、`target_type`、`target_id`、`read_at`、`created_at`。

### 3.3 计数与一致性

- 评论、批注、点赞的增删在与主记录同一事务里更新冗余计数。
- `view_count` 在详情接口里自增；同一用户短时间重复打开不做去重（P1 再考虑按天去重）。
- 逻辑删除的记录不参与列表与计数。

## 4. 接口契约

统一挂 `/api/community/**`，全部要求 `Authorization: Bearer <accessToken>`；无 token 或 token 无效返回 `401`，前端先自动续期一次，仍失败才回登录页。响应沿用 `{"code":200,"data":...}`，错误必须有可展示的 `message`。

### 4.1 文章

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/community/articles?category=&tag=&q=&sort=latest\|hot&limit=&offset=` | 列表；`limit` 默认 20、上限 50 |
| GET | `/api/community/articles/{id}` | 详情；含作者昵称、我的点赞状态、是否作者 |
| POST | `/api/community/articles` | 发布；`title`、`category`、`tags`、`bodyMd`、`summary?`、`coverUrl?` |
| PATCH | `/api/community/articles/{id}` | P0 仅作者可改标题/摘要/标签/封面；正文不可改（见 5.2） |
| DELETE | `/api/community/articles/{id}` | 作者软删；管理员走 `/admin/api/community/**` |

### 4.2 评论

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/community/articles/{id}/comments?sort=hot\|latest&limit=&offset=` | 根评论分页，每条带前 3 条回复与回复总数 |
| GET | `/api/community/comments/{id}/replies?limit=&offset=` | 楼中楼分页 |
| POST | `/api/community/articles/{id}/comments` | `{body, replyToId?}`；无 `replyToId` 为根评论 |
| DELETE | `/api/community/comments/{id}` | 评论作者、文章作者、管理员可删 |
| POST / DELETE | `/api/community/likes` | `{targetType, targetId}` |

### 4.3 划线批注

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| GET | `/api/community/articles/{id}/highlights` | 整页划线段 + 每段人数 + 是否我划的 + 批注预览 |
| POST | `/api/community/articles/{id}/highlights` | `{blockIndex, startOffset, endOffset, quote, prefix, suffix}`；已存在则只加 `highlight_user` |
| DELETE | `/api/community/highlights/{id}` | 移除我的划线；没人划了就软删该段 |
| GET | `/api/community/highlights/{id}/annotations?limit=&offset=` | 该段全部公开批注 |
| POST | `/api/community/highlights/{id}/annotations` | `{body}` |
| DELETE | `/api/community/annotations/{id}` | 作者或管理员 |

### 4.4 其他

| 方法 | 路径 | 说明 |
| --- | --- | --- |
| POST | `/api/community/uploads/image` | 图片上传，返回 URL；P0 只允许 jpg/png/webp/gif |
| POST | `/api/community/reports` | `{targetType, targetId, reasonCode, detail?}` |
| GET | `/api/community/me/articles` / `comments` / `annotations` | 我的页面 |
| GET | `/api/community/meta` | 分区与标签计数，供筛选器 |

### 4.5 管理端

`/admin/api/community/articles`、`comments`、`annotations`、`reports`：列表、隐藏、恢复、封禁用户。复用现有 admin 鉴权。

## 5. Markdown 与划线锚点

### 5.1 选型

- **编辑器**：`md-editor-v3`（Vue 3 + TS，内置工具栏、分栏预览、目录、图片上传回调、KaTeX 与代码高亮）。只在前端使用，不引入服务端渲染。
- **阅读页渲染**：`markdown-it` + `DOMPurify`。渲染时给每个**顶层块**包一层 `<div data-block="i">`；列表、引用等嵌套内容作为一个块处理。
- **公式**：`markdown-it-katex`（或 md-editor-v3 自带）；**代码**：`highlight.js`。
- **安全**：禁用 Markdown 内联 HTML（`html: false`），渲染后再过 DOMPurify。外部链接一律交给系统浏览器打开，不在应用内加载。
- 图片只允许上传接口返回的 OSS 地址或 https 外链；`data:`、`javascript:` 一律丢弃。

### 5.2 锚点与文章编辑

划线锚点 = 顶层块序号 + 块内 `textContent` 字符区间 + `quote` + 前后文。

**P0 决定：文章发布后正文不可修改**，只能改标题、摘要、标签、封面，或删除重发。这是保证锚点不漂移最省事的硬约束。

P1 再做版本化编辑：修改生成新 `version`，旧版本的划线保留只读；阅读旧版本时顶部提示「作者已更新，正在查看第 N 版」。

渲染器升级可能导致块切分变化。加载划线时用 `quote` + 前后文在目标块内重新定位；找不到就显示「原文已变化，划线位置可能不准」并把该段收进右侧「想法」栏，不强行画在错的位置。

### 5.3 划线交互

- 选中正文文字 → 浮动条「划线」「写想法」「复制」。选区自动收拢到同一块内；跨块选择时不提供划线。
- 点「划线」立即创建，乐观更新；同一区间多人划线合并成一条高亮，悬浮显示「N 人划线」。
- 点高亮 → 气泡列出该段全部公开批注 + 输入框；右侧「想法」栏按正文顺序列出整页批注，点击双向定位。
- 开关「全部想法 / 只看我的」；自己的划线用略深一档的强调色，其他人的用中性高亮底色，颜色只从 token 取。
- 批注默认公开。P0 不做私密批注；P1 加入「仅自己可见」时，列表接口按可见性过滤。
- 不允许在图片、代码块、公式上划线；这些块不参与锚点。

## 6. 评论交互（B 站两级）

- 根评论默认按「热度」排序，可切「最新」。热度 = 点赞 + 回复加权，服务端算，规则写死在接口文档里。
- 每条根评论下方展示前 3 条回复；「展开 N 条回复」拉取剩余，平铺不递归。
- 回复楼中楼时输入框提示「回复 @某某」；服务端把 `root_id` 归一化到根评论。
- 点赞即时切换；删除后显示「该评论已删除」占位，保留楼层结构。
- 评论不支持 Markdown、图片和 @ 之外的富文本；换行保留，连续空行折叠。
- 文章作者可以删除自己文章下的任意评论；管理员同理，走管理端。

## 7. 限制与三处对齐

| 项 | Rust / 服务端 | nginx | 前端预检 |
| --- | --- | --- | --- |
| 标题 | ≤ 120 字 | — | 输入框计数 |
| 正文 | ≤ 100,000 字 | `client_max_body_size 8m` | 发布前计数 |
| 摘要 | ≤ 300 字 | — | 计数 |
| 标签 | ≤ 5 个，每个 ≤ 16 字 | — | 上限提示 |
| 评论 | ≤ 2,000 字 | — | 计数 |
| 批注 | ≤ 1,000 字 | — | 计数 |
| 单图 | ≤ 5 MB，jpg/png/webp/gif | 同上 8m | 选择时校验 |
| 每篇图片 | ≤ 20 张 | — | 上传计数 |
| 列表分页 | `limit` ≤ 50 | — | 固定 20 |
| 发文章频率 | 5 篇/天 | 限流 zone | 失败提示原因 |
| 评论频率 | 50 条/天 | 同上 | — |
| 批注频率 | 200 条/天 | 同上 | — |

超限错误必须带具体原因（例如「今天已发布 5 篇文章，明天再试」），不能只回 429。

## 8. 治理

- **先发后审**：发布即公开；举报进入 `community_report` 待处理队列。
- 举报原因固定枚举：垃圾广告、人身攻击、隐私泄露、违法违规、侵权、其他（需填说明）。
- 管理员可以隐藏文章/评论/批注、封禁用户；隐藏后作者看到「已被管理员隐藏」及原因码。
- 作者可随时删除自己的内容；删除是软删，管理端仍可追溯。
- 新用户（注册 7 天内）发文章先进入 `status=0 待审核`？**P0 不做**，先发后审 + 举报足够；若上线后出现刷屏再补。
- 文章页底部固定一句：「社区内容由用户发布，不代表平台观点；违法违规内容可举报。」

## 9. 页面与视觉

实现前需要四张参考图并获你同意：

1. XJTU-HUB 文章流（分区、排序、搜索、写文章入口、空状态）。
2. 文章详情（正文 + 右侧想法栏 + 高亮样式 + 浮动工具条 + 批注气泡）。
3. 评论区（根评论、楼中楼展开、回复态、删除态）。
4. 写文章页（左右分栏编辑预览、发布栏、图片上传态）。

复用现有组件：`UiButton` / `UiIconButton`、`MenuSelect`、`SettingGroup` / `SettingRow`、`PageTabs`。不新造按钮、弹窗、下拉；颜色只用 token；禁用态交给组件。

## 10. 分期

**P0（第一版）**

- 文章流、详情、发布（正文发布后不可改）
- 两级评论、点赞、删除
- 划线 + 公开批注 + 右侧想法栏
- 举报
- 我的文章 / 我的评论 / 我的批注（简单列表）
- 服务端表、接口、图片上传、管理端隐藏

**P1**

- 文章版本化编辑
- 私密批注、只看我的
- 收藏、通知（回复/批注/点赞）
- 草稿（本地 + 服务端）
- 热榜与搜索优化

**P2**

- 关注、推荐流、@ 提及、富文本块

## 11. 待你拍板

1. ✅ 已确认：名为「XJTU-HUB」，默认页新增第八个卡片，点进去是独立子页面，与帖子中心/板块详情页平级。
2. 分区直接用现有五个内容板块 id（社团/课程攻略/校园生活/吃货天堂/生涯分享），还是单独一套（学习/生活/经验/问答）？
3. P0 文章正文发布后不可编辑，接受吗？
4. 图片存 OSS（ApiHub 新增上传接口）还是 P0 先只支持外链图片？
5. 点赞、收藏是否进 P0？我建议点赞进、收藏不进。
6. 旧的 `posts` / `comments` 表确认废弃、不再复用？
