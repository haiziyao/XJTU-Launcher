# Team Work 插件：概念与参考图

更新：2026-11-25
状态：**概念稿，待用户确认；尚未改插件代码。**

来源项目：`~/Developer/HZY/jxtProject`（JXT 实验资料平台，Next.js + Prisma/MySQL + MinIO）。
本插件把它的功能收进 XJTU Launcher，作为内置插件；接口改为 ApiHub 的社区 JWT，不直接复用原项目密码登录和 MySQL。

参考图（1280×800，用 Launcher 现有 token 渲染）：

- [概览](mock-overview.png) — 项目介绍、进度、成员、附件、待办与最近实验
- [实验记录](mock-experiments.png) — 标签筛选、表格列表、新建入口
- [实验文档](mock-document.png) — 阅读态、目录、补充笔记、图片与导出
- [待办](mock-todos.png) — 新建表单、当前待办、逻辑删除历史

## 1. 原项目功能清单

| 模块 | 现有功能 | 来源 |
| --- | --- | --- |
| 项目概览 | 项目名、介绍、进度步骤、成员/教师资料、实验数、本周新增 | `dashboard/page.tsx` |
| 项目资料 | 项目说明分段 CRUD、附件上传/预览/下载/删除 | `project/sections`、`project/attachments`、`upload` |
| 实验记录 | 列表、标签筛选、新建、删除、详情读取 | `experiments/page.tsx`、`api/experiments` |
| 实验文档 | Markdown 正文（Vditor IR/WYSIWYG/源码）、阅读目录、公式、代码、表格、导出 `.md`、未保存提醒 | `experiments/[id]`、`markdown-editor`、`markdown-reader` |
| 实验元信息 | 标题、记录人、日期、简介、标签 | `Experiment` |
| 补充内容 | 补充笔记、实验图片、图片上传与删除 | `ExperimentNote`、`ExperimentImage` |
| 标签 | 列表、创建、删除、按标签筛选 | `api/tags` |
| 待办 | 标题、紧急程度、截止日期、详情、完成/删除/恢复、历史 | `todo/page.tsx`、`api/todos` |
| 文件 | 20MB 内上传、图片/PDF 预览、下载代理 | `api/upload`、`api/files/proxy` |
| 登录 | 单独访问密码 + JWT Cookie | `api/auth/login` |

## 2. 插件信息架构

侧栏新增一个内置插件入口 **Team Work**（分类建议「创新小港」，最终待定）。

```
Team Work
├─ 概览
│  ├─ 项目介绍 / 进度
│  ├─ 成员与教师
│  ├─ 项目附件
│  └─ 待办与最近实验摘要
├─ 实验记录
│  ├─ 标签筛选 / 搜索
│  ├─ 新建实验
│  └─ 文档详情
│     ├─ 阅读 / 编辑
│     ├─ 补充笔记
│     ├─ 实验图片
│     └─ 导出 .md
└─ 待办
   ├─ 新建
   ├─ 当前 TODO
   └─ 历史（逻辑删除，可恢复）
```

- 不单独做登录页：直接复用 ApiHub 社区账号；未登录时显示现有的统一登录入口。
- 不单独做「标签管理」页：在实验记录页的筛选条和新建实验弹层里管理。
- 项目说明、进度、成员和附件并进「概览」，不拆第四个一级页签。
- 文档详情是子页面，保留 `← 实验记录` 返回；不做弹窗，避免长文被压缩。

## 3. 样式方向

- 全部使用 Launcher token：主色 `#1f6fe5`、白色面板、`--surface-subtle` 分组、12px 卡片圆角；不引入原项目的 Tailwind 蓝色顶栏和深色登录页。
- 页面级切换用 `PageTabs`（概览 / 实验记录 / 待办）；标签筛选用紧凑 chip；表格用 `DataTable` 语义，不手写一套表格样式。
- 实验文档采用居中纸张 + 右侧目录，阅读态 13.5–14px、行高 1.9；编辑态用同一版心，不把编辑器塞进小卡片。
- 待办紧急程度同时显示圆点和文字/日期，不只用颜色；删除是逻辑删除，历史区可恢复。
- 空态、错误、未保存、上传中都用文字说明，不使用装饰性占位卡片。

## 4. 交互约定

- 实验列表单击行进入阅读态；「编辑」进入同一文档的编辑态。
- 编辑正文、元信息统一一个保存按钮；`Ctrl/⌘ + S` 保存；离开前提示未保存。
- Markdown 编辑器建议复用原项目的 Vditor 方案（IR / 所见即所得 / 源码、公式、表格、代码、图片上传），但需确认打包体积与资源路径；备选是现有 Markdown 渲染器 + 轻量编辑区。
- 图片和附件都先上传文件，再引用文件 id；预览/下载走 ApiHub 文件代理，不暴露对象存储密钥。
- 待办完成、删除、恢复都是局部更新；任何写操作失败保留输入。

## 5. 待确认

1. 插件名用英文 **Team Work**，还是中文「团队协作」/「实验资料」？
2. 分类放「创新小港」还是「拓展发明」？
3. 是否多人共用一个团队空间？需要角色（负责人/编辑/只读）吗，还是先按 ApiHub 账号全权限？
4. 文档编辑器是否接受 Vditor 的体积与依赖？还是先用现有渲染器做只读 + 简易编辑？
5. 附件/图片存 ApiHub 对象存储还是复用现有项目 MinIO？建议 ApiHub 统一存储，避免把 MinIO 密钥带进客户端。
6. 是否需要把实验记录导出为 PDF/Word，还是先只保留 `.md`？

## 6. 建议清单

```json
{
  "id": "cn.xjtu.team-work",
  "name": "Team Work",
  "version": "0.1.0",
  "category": "lab",
  "author": "…",
  "license": "MIT",
  "description": "实验资料、团队记录与待办协作",
  "enabledByDefault": false,
  "icon": "flask-conical",
  "page": { "type": "teamWork" }
}
```

`page.type` 与分类都是建议值；确认后再改 `manifest.rs` 与 `App.vue`。

## 7. Mock 接口

见 [API.md](API.md)。接口只作为讨论稿，尚未实现；当前没有调用任何 Team Work 服务。
