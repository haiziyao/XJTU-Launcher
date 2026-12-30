# 项目工作约定

本文件是 coding agent 必须遵守的**硬约束**。完整细则见 [约定手册](dev-docs/CONVENTIONS.md)；两者冲突时以约定手册为准。当前已知的同类隐患见 [Agent 审计记录](dev-docs/planning/agent-audit-2026-11-30.md)。

Claude Code 另有一份精简入口 [CLAUDE.md](CLAUDE.md)，内容不重复。

## 0. 开始工作前

先读：[开发须知](dev.md)、[开发待办清单](todo_list.md)、[验收清单](acceptance_list.md)、[开发文档索引](dev-docs/README.md)、[开发指南](dev-docs/DEVELOPMENT.md)、[约定手册](dev-docs/CONVENTIONS.md)、[需求时间线](dev-docs/planning/need-do.md)。项目 skill 在 [skills/](skills/)（`xjtul-style`、`xjtul-plugin`、`xjtul-push`）。

`dev-docs/archive/` 是历史讨论，不能用旧记录覆盖后来明确的用户决定。

## 1. 项目边界

**技术栈**：Rust + Tauri 2 + Vue 3 + TypeScript，目标 macOS / Windows。校园功能先研究本地 XJTUToolBox 再独立适配；复用 GPL-3.0 代码前核对分发要求。

**目录分层**（详见 [代码结构](dev-docs/architecture/CODE_STRUCTURE.md)）：

| 位置 | 放什么 |
|---|---|
| `src-tauri/src/commands/` | Tauri 命令入口 |
| `src-tauri/src/{core,identity,campus,school,agent,plugins,features,workbench}/` | 后端领域模块 |
| `src/features/<domain>/` | 页面与页面私有逻辑 |
| `src/shared/` | 跨功能逻辑 |
| `src/types/<domain>.ts` | 领域类型 |
| `src/styles/` | 全局样式与 token |

**设计审批**：新前端必须先有参考图，且用户明确同意设计与开始实现。

| 范围 | 状态 |
|---|---|
| `docs/design/plugin-market-v2/` 软件更新部分 | 已获准（插件市场部分由内置插件中心取代） |
| `docs/design/campus-v0.6/` | 范围与信息架构已确认；B 版导航、待办、课程资料版式已获准 |
| 社区板块列表页 / 详情页 | 样式经用户同意（2026-11-18） |
| Team Work v2（`docs/design/team-work-v2/`） | 已获准并实现（2026-11-28） |
| 官网社区广场 | 无边框第二版已获准，已实现，待用户验收 |
| 官网交大 Launcher 安卓版页面与导航 | 评审稿已获准，preview.3 已上线 |
| 官网方向配图、B 版爱心、七页导航、反馈表单和 Olympus 宣传页第二版 | 方案已获准，已上线，待用户验收 |
| 0.9.3 预约中心图书馆 2D / 3D 选座 | 2026-12-31 用户看过桌面 v1 参考稿后要求先移植。临时排布仍待评审，新设计需另行确认。后续改动基于 0.9.3 版本分支，累积一批后再发版 |
| 0.9.2 设置、插件中心标签间距，待办与白板小窗口布局 | 右侧对照稿全部方案、实施及发布已获准，0.9.2 已发布（2026-12-27），成品待用户验收 |
| 0.9.1 灵动白板小窗口顶部按钮点击优先级 | 右侧对照稿及实现已获准（2026-12-26），不改变按钮外观，成品待用户验收 |
| 0.9.0 灵动白板两步手绘引导和顶部画框圆角裁剪 | 参考稿及实现均已获准（2026-12-26），成品待用户验收 |
| 工作台 v1、社区广场默认页、字体库 | 已实现，视觉待用户验收 |
| `campus-agent-v1`（Agent / 评教页、最小化桌宠、`style-v1`） | **未获准**，不得按旧稿或设想改视觉 |

## 2. 会话与身份

- 校园登录态统一走 `LoginContext`（`identity/context.rs`）：读快照、写回校验代次；切换/删除账号、重新认证时关闭旧校园窗口、丢弃旧请求；缓存按账号隔离；多实例测试用 `--profile <name>`。
- **业务模块不得直接读写 `auth.json`，也不得自行读取 `sites[...]` 里的会话。**
- **会话缺失或失效时，先自动续期一次**：调用 `commands/session.rs` 的 `renew_*_session`（`renew_lms_session`、`renew_library_session`、`renew_gste_session`、`renew_portal_session` 等）。
- **禁止要求用户「先打开某页面 / 先登录某站点」**。自动续期失败时，说明缺的是什么（保存密码、验证码、学籍授权），而不是把动作转嫁给用户。
- 社区 accessToken 统一由一个 `community_ensure_token()` 提供（内部先续学籍再登录社区），各模块不得自行读取。
- **登录失效必须用结构化错误码判断**，禁止用中文文案做子串匹配控制续登。
- 账号状态结构必须携带 `error/reason`，读取失败不得伪装成「未登录」。

## 3. 网络与统一入口

- 所有 ApiHub 调用只走 `entrypoint_chain` / `send_on_chain`（**校内直连 → 学校 WebVPN → 云端**）。
- **禁止硬编码** `api.xjtu-launcher.cn`、`pi.xjtu-launcher.cn` 或任何 IP；预设地址由后端统一返回。
- 只有拿到可信 JSON 才算命中；代理登录页、非 JSON、5xx 对 GET 必须继续尝试下一级。
- 校园服务请求复用 `network::Transport` 与 WebVPN 映射，不得另建主机、另注 Cookie。
- 任何服务续期只能走 `commands/session.rs` 的 `renew_*`，不得在功能模块里重写登录流程。

## 4. 错误与提示

- 服务端错误信封必须携带可读原因（`message`）；客户端优先展示服务端原因。
- HTTP 4xx/5xx 透传 `message / msg / detail / error`，没有可读原因才用状态码兜底。
- 批量接口必须返回 `failures: [{ name, message }]`，不能只给失败数量。
- 自动动作（如自动续期）可以静默重试，但失败必须留下可查原因，供下一次显式操作或诊断日志使用。
- 降级保留登录态时，必须标记 `verified / stale` 与原因。

## 5. 界面

只使用 `src/components/ui/` 的组件：

| 场景 | 组件 |
|---|---|
| 按钮 | `UiButton` / `UiIconButton` |
| 弹窗 | `SettingsDialog`（全屏预览类如需例外，抽共享 `UiDialog`） |
| 下拉 | `MenuSelect` |
| 列表/设置 | `SettingGroup` / `SettingRow` / `ListItem` / `DataTable` |
| 页面骨架 | `PageHeader` / `PageTabs` / `SegmentedTabs` / `SectionHeader` |
| 状态 | `EmptyState` / `InlineAlert` / `Skeleton` |

- 禁止新增 `.cv-btn` 之类的自建按钮/下拉/对话框样式；颜色只用 token（`--surface`、`--accent-*`、`--danger`、`--warning` 等），禁用态交给组件的 `disabled`，不手写 `opacity` 或固定色值。
- [桌面端间距](dev-docs/CONVENTIONS.md#桌面端间距)按内容关系选档，组内近、组间远。复用组件内部间距，实测渲染边界并核对字形留白、裁切与重叠。
- 视觉调整必须先有参考图并获得用户同意。

## 6. 数据与凭据

- 凭据保存在 `~/.xjtu-launcher/auth.json`，不使用系统钥匙串。密码、Cookie、API Key、令牌、私钥**不得进入日志、截图或仓库**。
- 隐藏的 `~/.xjtu-launcher` 放设置、凭据与缓存（`config.json`、`auth.json`、`storage.json` 在顶层；`cache/`、`plugins/`（含 `plugins/settings/`）、`agent/`、`resources/`、`state/` 在子目录；`resources/icons/` 放用户自备图标，见 [ICONS.md](dev-docs/reference/ICONS.md)）。
- 用户文件放可见的 `xjtu-launcher-file`（默认 `~/Documents/xjtu-launcher-file`，含 `workspace/`、`plugin/`、`download/`），位置可在「应用设置 → 存储」改，记录在 `storage.json`。
- 随应用发布的内容资源放仓库 `resources/`；`~/.xjtu-launcher/resources/community/` 可覆盖内置资源站点。
- 界面路径一律显示为 `~/...`，不出现用户账号名。
- 迁移必须「先复制核对、再切换、最后删旧」；`auth.json`、`config.json`、`storage.json` 与隐藏目录里的应用数据不参与迁移。

## 7. 写操作

- 评教、作业提交、工作台文件编辑必须「先预览 → 用户明确要求 → `confirm=true`」。
- 结果不明不自动重试；取消不宣称撤回。
- 写操作的「已保存 / 已删除」提示必须以后端确认为准；后台失败不得同时显示成功。
- 工作台路径不得越出当前账号的工作区根目录；提交成功后的自动归档只复制并绑定，失败只警告。

## 8. 服务端与部署

- 部署目标是香橙派（`https://pi.xjtu-launcher.cn`），systemd 服务必须 `enabled` 并带 `Restart`；健康检查见 `XJTU-ApiHub/deploy.md`。
- 链路上每一层都要有限制：上传/下载的体积、超时、重试同时落在 Rust、服务端 nginx（`client_max_body_size`）、前端预检，数值一致并写进部署文档。
- 运维动作脚本化、可重复执行；不得设计成「需要用户手动执行某条命令」才能正常使用。
- 每个对外服务只开放必要端口；管理类接口默认只走 HTTPS。

## 9. 分支与发版

- 分支命名不做要求；每个功能或修复完成后必须并入当前版本分支；**不要凭记忆假设分支名，先看 `git branch -a`**。
- 发版时冻结版本分支，同步到 `dev` 做集成测试；`dev` 只做集成与测试，测试人员验证后给 PR 加 `tested` 标签，再由 `dev` 合入 `main`。
- `main` 是发布分支，禁止直接推送、删除与强推；`main` 更新后由工作流自动发版。
- 每位开发者使用自己的 Git 身份（仓库级配置），不要冒用他人姓名或邮箱。

## 10. 验收与文档

- 每次发版按 [模板](docs/releases/TEMPLATE.md) 新建 `docs/releases/v<版本>.md` 并登记到 [索引](docs/releases/README.md)；GitHub Release、镜像 `latest.json` 的 `notes` 与 README 下载链接必须指向同一版本。
- 验收表述必须区分：**代码实现 / 自动测试通过 / 真实账号或真机验证 / 用户验收**。未部署的服务、未测试的平台、未获准的设计必须如实说明。
- 更新源为 HTTPS `https://xjtu-launcher.cn/latest.json`；0.5.x–0.7.0 旧客户端仍内置 HTTP IP，旧路径与 80 端口保留到旧版装机量可忽略。`core/config.rs`、`AppUpdateSettings.vue`、`tools/prepare-release.mjs` 保持 HTTPS-only，见 [P0.md](dev-docs/operations/P0.md)。
- 插件中心只展示随应用发布的内置插件（校园广场 / 拓展发明 / 创新小港 / 已安装插件），没有远端市场；插件只有启用开关，侧栏入口跟随启用状态；插件设置存 `~/.xjtu-launcher/plugins/settings/`。不要写入假域名、假版本或伪造插件；功能接入真实接口后同步更新插件元数据。
- `docs/` 面向使用者与产品；`dev-docs/` 面向开发者。`dev.md` 是开发入口，`todo_list.md` 只记没做的开发项，`acceptance_list.md` 是验收清单。规则只改 `dev-docs/CONVENTIONS.md`；开发进度记 `todo_list.md`，验收状态记 `acceptance_list.md`，背景与实现细节记 `dev-docs/planning/need-do.md`；最后同步本文件摘要。

## 11. 提交前自查

- [ ] 会话路径走 `LoginContext`，没有直读 `auth.json` 或 `sites[...]`
- [ ] 会话缺失时先自动续期，没有要求用户手动打开页面
- [ ] 没有新增硬编码域名 / IP
- [ ] 新接口、新命令的错误路径能说清原因
- [ ] 写操作的「成功」以前端收到服务端确认为准
- [ ] 新 UI 没有自绘按钮、弹窗、下拉或固定颜色
- [ ] 间距按档位和亲密性原则检查，记录了窗口、侧栏、测量端点与实际距离
- [ ] 新增的网络调用有体积、超时、重试上限
- [ ] 设计改动有参考图与用户同意
- [ ] 分支名来自 `git branch -a`，不是猜的
- [ ] 汇报时区分了「代码 / 测试 / 真机 / 用户验收」
