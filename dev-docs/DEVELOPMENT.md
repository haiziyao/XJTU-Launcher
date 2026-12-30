# 开发指南

当前版本为 0.9.2。Rust 依赖使用 crates.io 的 `xjtu-login-core` 0.3.0 及 `service` 特性，按 `src-tauri/Cargo.lock` 构建。已完成的代码与尚待验收的能力分别记录。

## 0.9.2 桌面布局（2026-12-27）

[本版说明](../docs/releases/v0.9.2.md)记录待办、灵动白板和设置分组的变化。桌面通用样式使用[五档间距](CONVENTIONS.md#桌面端间距)。[复测记录](../acceptance_list.md#桌面端间距实测)按窗口、侧栏宽度、渲染引擎与数据来源分别说明结果。

`dev-v0.9.2` 和 `dev` 上的 `a4a6137` 通过检查后，经 [PR #17](https://github.com/haiziyao/XJTU-Launcher/pull/17) 合入 `main`。[v0.9.2](https://github.com/haiziyao/XJTU-Launcher/releases/tag/v0.9.2) 指向 `04a0bc8`，两者文件树相同。北京时间 2026-12-27 17:51 上线。[正式工作流](https://github.com/haiziyao/XJTU-Launcher/actions/runs/52084540743) 中 Intel 构建第一次未分配到托管机，单独重跑后通过。两份 Mac 应用启动测试及官网同步、发布均成功。

从 GitHub 下载的 9 个发布文件全部通过 SHA-256 校验，官网 5 个文件与对应的 GitHub 文件逐字节相同。两个 `latest.json` 都有 6 条平台映射，3 份更新签名验证通过，`notes` 与[发布时的版本说明](https://github.com/haiziyao/XJTU-Launcher/blob/v0.9.2/docs/releases/v0.9.2.md)一致。用实际产物重建的 [downloads.json](../website/downloads.json) 与官网一致。

在 Apple 芯片 Mac 上分别验证 0.9.1 正式包在线安装后的手动重开和更新器「重新启动」。两次返回均显示 0.9.2，白板选择、侧栏收起状态和两步引导记录保留。Intel 版通过 Rosetta 运行，Windows 使用托管机测试验收包。真实校园账号、Windows 用户真机、Intel Mac 真机和使用体验仍待验收。

## 0.9.1 发布记录（2026-12-26 UTC）

[PR #15](https://github.com/haiziyao/XJTU-Launcher/pull/15) 通过三平台集成检查后合入 `main`。[正式发布](https://github.com/haiziyao/XJTU-Launcher/actions/runs/51955601398) 的标签 [v0.9.1](https://github.com/haiziyao/XJTU-Launcher/releases/tag/v0.9.1) 指向 `eb9a48c`。北京时间 2026-12-27 06:53 上线。Intel 版构建曾因未分配到托管机器而中止，重跑后完成，两份 macOS 应用均通过启动测试。

GitHub 的 9 个文件均通过 SHA-256 核对，3 个更新包的签名和版本校验通过。官网 5 个文件与 GitHub 完整文件逐字节相同。两份更新清单均有 6 个平台映射，`notes` 与[发布时的版本说明](https://github.com/haiziyao/XJTU-Launcher/blob/v0.9.1/docs/releases/v0.9.1.md)一致。用正式包生成的 `website/downloads.json` 与线上文件一致。

Apple 芯片 Mac 从 0.9.0 正式版在线升级，选择「稍后」并在原隔离环境重开。软件更新页显示 0.9.1，保留白板和收起的侧栏，两条手绘提示记录未改写。最小窗口的坐标点击、交互耗时与未覆盖项见[验收清单](../acceptance_list.md#桌面端与插件)。

## 0.9.0 发布记录（2026-12-26）

[PR #13](https://github.com/haiziyao/XJTU-Launcher/pull/13) 经 `dev` 集成测试合入 `main`，发布提交为 `14812bc`。[签名发布工作流](https://github.com/haiziyao/XJTU-Launcher/actions/runs/51921427727) 已完成。[v0.9.0](https://github.com/haiziyao/XJTU-Launcher/releases/tag/v0.9.0) 发布时标记为 Latest。发布时使用的[版本说明](https://github.com/haiziyao/XJTU-Launcher/blob/v0.9.0/docs/releases/v0.9.0.md) 与 GitHub 正文和客户端镜像的 `notes` 一致。

下载全部 9 个文件并核对 GitHub 的 SHA-256。用更新公钥校验两份 macOS 更新包及 Windows NSIS 安装包的签名和版本。两套清单的 6 个平台条目均指向对应资产，客户端镜像的 5 个下载地址均返回 HTTP 206，前 1024 字节逐一比对通过。官网的下载清单由正式文件重新生成并核对，仓库的静态副本已同步。

Apple 芯片 Mac 使用独立主目录与 WebKit 数据目录，从 0.8.2 正式包走线上检查、下载和安装。选择「稍后」退出，再用同一隔离环境启动，保留侧栏偏好且能看到升级介绍。更新后的应用内 19 个文件均与签名更新包一致。双架构启动、Windows 托管验收和未覆盖项见[验收清单](../acceptance_list.md#桌面端与插件)。

## 0.9.1 本地验收

在 macOS 仓库根目录执行以下命令。编译变量为验收应用指定独立的账号与设置目录，启动参数再隔离工作台文件。单独修改应用标识仍然会读到默认账号目录。

```bash
XJTU_LAUNCHER_HOME_DIR=.xjtu-launcher-acceptance-v091 npm run app:build -- --debug --bundles app --config src-tauri/tauri.acceptance.conf.json --no-sign
open -n "src-tauri/target/debug/bundle/macos/XJTU Launcher 验收.app" --args --profile v091
```

验收包仅用于本地调试。核对 [账号与登录验收项](../acceptance_list.md#账号与登录) 后再评估后续迁移。

旧版在首次运行时会创建 `state/`。用独立标识和独立目录区分新装与升级，使用空目录验证新装，预先创建空的 `state/` 模拟旧版。检查默认经典主页、跳过介绍、首次进入白板、通过九宫格和「白板设置」返回、重启后不再提示。不要通过清除日用配置来重置引导。

真实账号只读联调可指定已配置的独立验收 profile，运行 `XJTU_LAUNCHER_PROFILE=<验收配置名> cargo test --locked --manifest-path src-tauri/Cargo.toml --lib live_core_profile_and_drive_reads -- --ignored`。该测试经 LoginContext 新建内存会话，验证思源身份、课程和网盘分页、搜索、空间用量。需要该验收账号保存密码，不打印返回内容。

运行 `npm test -- src/components/spatial/FloatingCard.test.ts src/features/home/useHomeLayout.test.ts src/features/home/HomeView.test.ts` 可回归主页切换、排布记忆和白板动效。手测时对比最早入场的画框与最后入场的教务通知，确认两者都能在移入、按下、松开和移出时及时响应。展开九宫格并拖动时钟，再检查减少动态效果选项。

运行 `npm test -- src/App.test.ts` 检查经典主页、白板和个人页面切换时 macOS 拖动区的层级，Windows 不应出现此区域。用 900 × 640 的窗口点击九宫格中心，选择「经典主页」，再次进入白板。核对「问 Agent」可点，抽屉开关前后均能从顶部空白处拖动窗口。

## 代码与分支

`main` 已整合校园登录、原生校园窗口、本地 auth.json、校园后台适配、内置插件中心与 Updater 实现。README 面向使用者；工程资料集中在 `dev-docs/`，产品与设计资料在 `docs/`（分工见 [开发文档索引](README.md)）。

2026-11-11 起采用多人协作流程：分支命名不做要求；功能或修复完成后并入当前版本分支；发版时冻结版本分支，同步到 `dev` 做集成测试；测试通过后由 `dev` 创建 PR 合入 `main`，`main` 更新后由 `release.yml` 自动发版。`dev` 只做集成与测试，不直接开发。功能代码和开发资料尽量分别提交，保持面向使用者的目录结构。开发入口见 [dev.md](../dev.md)，开发待办见 [todo_list.md](../todo_list.md)，验收状态见 [验收清单](../acceptance_list.md)，需求详情见 [需求时间线](planning/need-do.md)。

2026-10-23 发布 0.3.3 后整理了本地分支：删除所有已合并的旧功能分支，只保留 `main`、`dev` 和当时的开发分支；历史仍可从提交和标签追溯。远端已合并的旧分支经用户确认后同样删除，远端只保留 `main` 与 `dev`。

## 开发环境

- Node.js 22.12+ 与 npm；依赖版本由 `package-lock.json` 固定。
- Rust 工具链；依赖版本由 `src-tauri/Cargo.lock` 固定。
- macOS：Xcode Command Line Tools。
- Windows：Visual Studio C++ Build Tools 与 WebView2。

```sh
npm ci
npm run dev
```

`npm run dev` 启动原生 Tauri 窗口，Vite 仅为开发资源服务。单独 `npm run dev:frontend` 不能替代客户端验收。

macOS 构建独立 App：

```sh
npm run app:build -- --bundles app
open "src-tauri/target/release/bundle/macos/XJTU Launcher.app"
```

若 cargo 不在 PATH，先执行 `source "$HOME/.cargo/env"`。当前机器 Rust 位于 `~/.cargo/bin/`。普通本地构建无需更新签名密钥。

## 目录与职责

| 路径                                                | 职责                                                                                                  |
| --------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `src/App.vue` / `src/main.ts` / `src/PetWindow.vue` | 主窗口、桌宠窗口入口与导航、配置持久化、账号刷新和插件入口                                            |
| `src/features/<domain>/`                            | 按功能分的页面、页面私有组件与逻辑，见 [代码结构](architecture/CODE_STRUCTURE.md)                     |
| `src/shared/`                                       | 前端 IPC 封装、缓存、领域计算、图标、通知、桌宠资源与更新状态                                         |
| `src/types/index.ts`                                | 领域类型统一转出                                                                                      |
| `src/composables/`                                  | 跨页面组合式函数                                                                                      |
| `src/components/ui/`                                | 通用行、分组、按钮、开关、标签、头像与空状态；按钮用法见 [按钮与通用控件](reference/UI_COMPONENTS.md) |
| `src/styles/`                                       | token、共用控件、页面、壁纸与桌宠样式                                                                 |
| `src/dev/`                                          | 仅开发期使用的图标对比页                                                                              |
| `src-tauri/src/lib.rs`                              | 模块声明、`run()` 与 IPC 注册表                                                                       |
| `src-tauri/src/state.rs`                            | 主窗口限制、任务锁和账号代次                                                                          |
| `src-tauri/src/commands/<domain>.rs`                | 按业务域拆分的 Tauri 命令                                                                             |
| `src-tauri/src/core/`                               | 配置、存储、缓存、网络与凭据加密                                                                      |
| `src-tauri/src/identity/`                           | 登录状态机、校园账号与直连 / WebVPN                                                                   |
| `src-tauri/src/campus/`                             | 课表、独立校园网页窗口、本地课表编辑与工具名迁移                                                      |
| `src-tauri/src/school/`                             | 教务查询、评教与校园服务后端（学籍、思源学堂、图书馆、场馆）                                          |
| `src-tauri/src/agent/`                              | Agent 运行时、模型厂商、MCP 配置与本机 MCP 端点                                                       |
| `src-tauri/src/plugins/`                            | 内置清单、分类校验、按插件的设置存储与回放截取存储                                                    |
| `src-tauri/src/features/`                           | 社区、字体、入口图标、个人图片、桌宠与更新                                                            |
| `src-tauri/src/workbench/`                          | 工作台文件、绑定与提交                                                                                |
| `plugins/`                                          | 编入二进制的内置插件清单                                                                              |
| `.github/workflows/`                                | 检查和手动触发的签名发布流程                                                                          |

## 持久化与运行边界

`~/.xjtu-launcher/auth.json` 保存校园账号、可选密码、会话与模型 API Key。按用户要求直接保存为本地 JSON，平时不用系统钥匙串。旧加密文件仅用于首次迁移；原文件与迁移失败的数据保留。不要把 auth.json 的真实内容放入调试输出。

2026-11-25 起，账号会话在进程内由 `LoginContext` 统一持有：启动加载一次，查询取快照，刷新函数经 `set_site`/`patch_account` 写回并校验账号代次；读查询会话失效时自动续登并重试一次，写操作不自动重试。实现与边界见 [校园登录运行时](architecture/AUTH.md)。

### 多实例 / 多账号测试（2026-11-25）

默认运行仍使用 `~/.xjtu-launcher` 与 `~/Documents/xjtu-launcher-file`。给启动参数 `--profile <name>`（或环境变量 `XJTU_LAUNCHER_PROFILE=<name>`）后，该实例改用 `~/.xjtu-launcher-<name>`、`~/Documents/xjtu-launcher-file-<name>`，凭据、设置、缓存、插件、Agent 与可见文件全部隔离；窗口标题会带上 profile。两个实例可以各登录一个校园账号，互不覆盖 `auth.json`。

- macOS：`"/Applications/XJTU Launcher.app/Contents/MacOS/xjtu-launcher" --profile alice`
- Windows：`xjtu-launcher.exe --profile alice`
- 名字只允许 1–32 个字母、数字、`-`、`_`，会转小写；默认不加参数行为不变。
- 两个实例默认都监听同一个 MCP 端口，测试时要错开端口或只开一个；插件设置与缓存已按 profile 分开。

应用数据分两处，布局照 Codex 的 `~/.codex`：

- `~/.xjtu-launcher`（隐藏，位置固定）：`config.json`、`auth.json`、`storage.json` 三个文件直接放在顶层；`cache/`、`plugins/`、`agent/` 与放零散小文件的 `state/`（`campus-accounts.enc`、`model-profiles.enc`、`device-id`、`pet-seen.json`、`timetable-custom.json`、`mcp.json`）在子文件夹。这一处不迁移。
- `xjtu-launcher-file`（可见，默认 `~/Documents/xjtu-launcher-file`）：`workspace/` 放资料库（按账号分目录），`download/` 放下载。只有这一处可以在「应用设置 → 存储」改位置。

新配置字段必须提供默认值，以保留旧文件中的侧栏、插件和个人偏好。远端插件使用 `installed.json` 原子保存清单与来源；本地导入继续使用 `plugin.json`。

写入统一经过 `src-tauri/src/core/storage.rs`：`storage::path(app, name)` 指向 `~/.xjtu-launcher`，`storage::file_path(app, "workspace" | "download")` 指向可见文件文件夹。文件位置记录在 `~/.xjtu-launcher/storage.json`，前端保存配置不会覆盖它。迁移（`storage_migrate`）只搬 `FILE_ITEMS`（`workspace`、`download`），按「复制 → 核对文件数与字节 → 写入新根 → 删除旧文件」执行：切换新根失败会删除副本并保留旧数据；目标文件夹已有同名数据、与当前根互相包含、是主目录、磁盘根或 `~/.xjtu-launcher` 内部时一律拒绝。下载对话框的默认路径由 `storage_download_path` 给出，落在 `<文件文件夹>/download`，文件名只保留最后一段。界面里的路径统一由 `storage::display_for` 换成 `~/...`，错误信息也只带最后一段文件名，避免出现用户账号名。启动时 `adopt_legacy` 把旧布局一次性搬过来：Tauri 应用目录下的 `config.json`、`storage.json` 进 `~/.xjtu-launcher`，`cache/`、`plugins/`、`agent/` 与各 `state/` 文件进对应子文件夹，`library/`、`downloads/` 进文件文件夹的 `workspace/`、`download/`。

校园查询结果另存一份展示缓存，用于“先显示上次结果，再后台刷新”（0.4.0）。`src-tauri/src/core/cache.rs` 把结果写到 `~/.xjtu-launcher/cache/<账号哈希>/<键哈希>.json`，读取始终按当前活动账号定位目录，因此切换账号后不会读到上一账号的数据；写入发生在产生结果的那次查询里：前端把缓存名随 `school_query` 传入，后端用该查询固定的账号快照选择目录，所以切换账号后才返回的慢请求只会写回旧账号，不会污染新账号。主动删除账号时整个账号目录一并删除。写入先落临时文件再重命名，单个条目上限 8 MB，读取失败或内容损坏一律视为未命中。前端 `src/shared/cache.ts` 只负责读取与应用：页面先应用旧值，再发请求并用新结果替换；课表在启动后（已登录且已启用）立即读缓存并刷新。缓存只用于展示，不参与会话、登录、提交或任何判断，也不写入日志。实时性强的数据刻意不缓存：图书馆座位、场馆时段、评教列表与预览、思源学堂活动详情（含提交状态），这些页面只在请求返回后显示。缓存文件含学籍、成绩等个人信息，截图或排障时不要直接贴出 `cache/` 内容。

个人页的 MCP 模式由 `expose.rs` 提供，只监听 `127.0.0.1` 的 `POST /mcp`（默认 `39217`，端口来自配置 `mcpServerPort`，用户可改），不做请求认证。它复用 `agent::tools::builtin()` 的校园工具，按配置 `mcpServerEnabled` 与 `mcpServerDisabledTools` 启停和筛选；开关与端口在下次启动时恢复监听，端口被占用时保留原监听并给出原因。工具面覆盖全部现有校园查询与公开校园通知，以及三个写工具（作业提交、评教提交、本机课表修改）。`campus_lms_submit` 默认 `confirm=false` 只做预览，文件不上传、作业不提交；只有 `confirm=true` 才上传附件并提交。`campus_evaluations_submit` 不接受直接作答，必须先由 `campus_evaluation` 的 `action=preview` 生成预览并返回 `previewId`，再带 `confirm=true` 提交；预览 15 分钟过期，并与账号、会话代次绑定。作业写工具会再次校验活动必须是作业、文件必须是绝对路径的普通文件、扩展名在允许列表内、不位于 `.ssh` / `.xjtu-launcher` 等凭据目录、非符号链接，单文件 100 MB、单次 200 MB；任一写工具的提交结果不明时都直接返回“结果未知”，不自动重试。由于接口无请求认证，只应在本机使用，不得监听局域网；无论读写，都不转发外部 MCP 服务或读取凭据，工具本身也不返回密码、Cookie 或 API Key。

校园网页只复用账号所持有的会话，不能承诺所有学校网站免登录。窗口不得拥有启动器主窗口的 IPC 权限，账号变化时关闭旧窗口。后端查询必须固定账号快照并核对会话代次。

## 当前可用与未完成项

| 状态                        | 范围                                                                                                                                                                     |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 已有用户实测                | 校园账号登录、账号恢复和真实课表                                                                                                                                         |
| 已实现，待进一步验收        | 原生校园窗口逐站认证、内置插件中心（桌宠已全线关闭，字体美化页待验收）、更新设置                                                                                         |
| 已实现，待用户验收          | 生活分区拆成预约中心与个人画像两个默认启用插件；考勤并入学业；个人画像概览、体测与场馆新版式                                                                             |
| 后台已适配，页面未完成      | 本科成绩、考试、空教室、全校课程、校历、评教、考勤、校园卡、体测、校园通知（已作为 Agent / MCP 工具，暂无页面）                                                          |
| 已用真实账号验证（部分）    | 思源学堂课程 / 分类活动 / 活动详情 / 附件下载 / 回放地址 / 回放视频直链；作业上传流程（临时 1 字节文件上传后已删除）。作业正式提交只实现了协议与预览，尚未用真实作业执行；图书馆座位登录与楼层 / 区域 / 座位查询（2026-11-28 校园网直连） |
| 页面已实现，待联调          | 学籍档案、图书馆 2D / 3D 与列表选座、预约及换座、场馆清单 / 时段 / 订单                                                                                                                         |
| 接口已实现，未接页面        | 体育平台：体测详情历史 / 视力 / 预约 / 免测、乐跑、体育课、场馆、比赛；移动交通大学：待办、消息、个人资料、服务目录、场馆预约、校车                                      |
| 已实现，待用户验收（0.3.3） | 个人页 MCP 模式：本机接口（端口可改、失败回退原端口）、逐项开放工具、按分类展示名称 / 说明 / 可达性                                                                      |
| 已实现，待真机验证          | 自定义入口图标：`~/.xjtu-launcher/resources/icons/icons.json` 映射到主侧边栏、插件入口与畅行校园分区，见 [ICONS.md](reference/ICONS.md)                                  |
| 已实现，待真机验收          | 社区广场 v1：五个板块卡、我的收藏、中下部分普通 / Agent 搜索、资源站点页、Agent 设置「开启搜索服务 Agent」开关；除资源站点外的板块页仍为待开发，内容包未实现             |
| 已实现，待真机验收          | 思源网盘插件：资源库浏览/搜索/筛选/分页、整文件与分片上传、分片合并下载、新建/重命名/删除/关联处；本地 WebDAV 网关（`127.0.0.1`、Basic Auth、虚拟目录、分片流式下载）；默认开启，插件中心与插件页均有开关；MCP 新增浏览/下载/编辑三个工具 |
| 已实现，待用户验收（社区登录） | 社区广场 ApiHub 登录门禁：左右分栏登录页、首次注册昵称与隐私同意、`accessToken` 按校园账号保存、进入时 `/api/me` 校验；真实账号已验证登录接口 |
| 待开发                      | 研究生教务、LMS 讨论 / 问卷正文、场馆预订、通知页面、校园生活模块、社区同步                                                                                      |
| 已部署                      | 应用更新镜像与官网走 `https://xjtu-launcher.cn`（证书 2026-11-23 上线，见 [P0.md](operations/P0.md)）；更新源已在仓库切到 HTTPS，下一版发布生效                            |
| 待部署                      | 官网反馈页 P0.5 页脚与按钮改动；证书自动续期定时任务                                                                                                                     |

Agent 已接入全部现有校园查询，并新增思源学堂作业提交与评教两条写路径；写操作统一采用“预览 → 用户确认 → confirm=true 提交”的两步式，结果不明不重试。模型配置完成不代表 Agent 已用真实模型完成端到端验证。现有 Agent 和评教页面新稿仍未获准，不能按旧稿直接改动视觉。

## 检查与本轮记录

较大一批修改后统一执行相关检查：

```sh
npm test
npm run build
npm run format:check
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

原生 Cookie 隔离示例为 `cargo run --locked --manifest-path src-tauri/Cargo.toml --example campus_browser_smoke`，仅在需要核验校园窗口改动时运行。

插件市场轮次结果（历史）：前端 9 项测试通过，Rust 44 项通过、2 项联网探测默认忽略，Clippy 和格式检查通过。真实 HTTP 联调覆盖目录、下载、摘要失败、安装、来源保存和移除。独立 macOS App 已构建并打开，确认原生窗口及插件市场入口；Windows、正式签名更新和完整页面交互仍待验收。

0.3.3 校园后台轮次：Rust 84 项通过、6 项联网探测默认忽略，Clippy（`-D warnings`）与 `cargo fmt --check` 通过，`npm run build` 通过。新增覆盖账号 `sites` 校验、hello JWT 落地与 systemType 兜底、hello OAuth 的 HTTP 中转放行、LMS / 图书馆 / 场馆字段映射与错误页面识别、HTTP 来源白名单与后端白名单。四套新后端中 LMS 已完成真实账号只读联调，学籍、图书馆与场馆尚未联调（图书馆与场馆需校园网）；对应页面按同一校园子页样式实现，并在不可用时标注具体原因（WebVPN、未接后台或未实现），前端 15 项测试与构建通过。本批未替换独立发布的 App。

2026-10-23 修复体测查询：`Client::connect` 之前没有发送 User-Agent，CAS 返回统一认证登录页而不是服务票据，连接被判成功，随后体测接口提示“登录信息失效”。现在使用统一 UA，并在落地到 `login.xjtu.edu.cn` 时视为会话失效；已用本机真实账号完成只读学年查询（返回 6 个学年），成绩明细仍需页面验收。新增忽略式实测探针 `live_fitness_session_probe`。

2026-10-23 修复思源学堂登录：LMS 的 CAS 登录会先经过 `identity1.xjtu.edu.cn` 的 Keycloak broker（`/auth/realms/xjtu/...`）再回到 `login.xjtu.edu.cn`，该主机此前不在传输白名单，登录在重定向阶段即被拒（页面报“校园跳转地址不受支持”）。现在仅把该 HTTPS 主机加入白名单；它只中转登录跳转，不接收账号密码。已用本机真实账号实测：登录成功，课程 58 门、抽查课程活动分别 106 / 13 / 45 条。新增忽略式探针 `live_lms_session_probe`。

2026-10-23 按钮统一：所有文字按钮改由 `UiButton` 渲染，纯图标按钮统一为 `UiIconButton`（xs 20 / sm 24 / md 28，quiet / accent / primary / neutral / danger / inherit）。删除了页面里各自实现的 `history-new`、`icon-button`、`agent-icon-button`、`agent-send-circle`、`text-action` 等样式，`notice-close` 只保留外边距。页面级标签栏抽成 `PageTabs`（透明底、底部细线、主题色选中），应用设置、Agent 设置与插件市场共用；`SegmentedTabs` 只保留给分组内的紧凑筛选（思源学堂活动分类）。页头操作按钮统一为 `sm` 尺寸。控件底色改用 `--control-bg` / `--control-border` / `--control-sunken`：有壁纸时按钮、输入框、选择器和分段标签轨道变为半透明，原生 `<select>` 去掉系统白色胶囊并改用统一的 chevron；选中态仍是实色浅底。导航行、选择卡片、开关和选择器触发器仍使用原生按钮，与组件一起记录在 [按钮与通用控件](reference/UI_COMPONENTS.md)。

2026-10-23 思源学堂内部页面：按用户要求改为“功能分类”而不是平铺活动。课程列表按学期（学年 + 学期）分组，新近学期在前；进入课程后顶部用分段标签切换分类，不再纵向堆叠所有分组。课程活动按类型分为作业、学习资料、课程回放、在线视频、直播课堂、讨论、问卷与其他活动，每类显示数量；点开活动进入详情页，显示时间、提交与成绩概况、活动说明（HTML 转为文本）、附件列表，并提供“打开”（校园窗口查看）与“下载”（另存为，流式写入所选路径）操作；录播课可取 `/api/lessons/{id}/player-url` 的回放地址并在校园窗口打开。新增 `Query::LmsActivity` 与命令 `lms_open_file`、`lms_save_file`：附件接口先 302 到 `media.xjtu.edu.cn`，只接受该 HTTPS 主机的跳转，下载上限 2 GB。已用真实账号验证：活动详情正常，回放地址可取得，附件实测下载 47 MB 视频成功。作业提交、讨论与问卷正文尚未实现。

2026-10-23 个人页 MCP 模式补强：按用户要求把端口改为可在页面编辑（默认 `39217`，范围 1024–65535；点“应用”先停旧监听再绑定新端口，绑定失败时回到原端口并显示原因，成功后才写入 `mcpServerPort`）。“查看工具”按课程与成绩、考勤、校园卡、体测、教室与校历分组；分类在 `expose.rs` 生成，页面与 `tools/list` 保持一致。“检查可达性”原来会带出“返回 73 个学期”这类查询细节，现在只显示“校园会话可用”或具体失败原因。工具当前都是查询，但文案与传输层不再写成永久只读，后续评教、预订等写操作可按同一接口加入。Rust 90 项测试（含新增的端口占用 / 释放复用测试）与 6 项联网探测（默认忽略）通过，Clippy（`-D warnings`）和 `cargo fmt --check` 通过。真实 App 验证：把 `mcpServerPort` 保存为 `39218` 后重启，监听切到 `39218`，`initialize`、`tools/list`（14 个工具）正常；改回 `39217` 后监听恢复。页面“应用”按钮的点击链路未完成端到端人工验证（macOS 自动化被其他前台应用抢占），留待验收。同日按反馈补上展开动画：MCP 详情和工具清单改为 `0fr → 1fr` 网格行高过渡（`src/styles/pages.css` 的 `.expand`），关闭时不再瞬间弹跳，也不会在收起过程中闪出“服务未启动 / 重试”；关闭状态用 `inert` 屏蔽不可见控件。动画帧未截图验证，待用户手感确认。

2026-10-23 README 重写：按用户反馈补齐功能描述，改为「校园账号与课表 / 学习 / 校园生活 / Agent / 本机 MCP 接口 / 插件与市场 / 桌面体验」分节；MCP 单独成节，写明端口、14 个工具、分类与逐项开关，并配两张截图；下载区补充系统要求。截图来自真实 Tauri App，存放于 `docs/screenshots/`（`home`、`campus`、`mcp`、`mcp-tools`）：拍摄时临时把显示名称、头像、壁纸与主题色换成中性值，未包含账号、学号、课程、余额或个人聊天内容，拍完已恢复原配置并重启应用。页面切换与滚动使用临时 dev-only 脚本，截图后已删除，源码未保留改动。

2026-10-23 0.4.0 体验优化（第一项）：按用户要求把“双击进入”改为单击。畅行校园的工具行（常用与分类）、校历行，以及插件市场的校园功能行与已安装行，现在单击行内空白处即可打开；行内的打开、置顶、上下移、开关和更多按钮仍按各自点击处理，不会误触进入。相关行增加指针光标与按下态。双击保留给侧栏分隔线重置宽度。

2026-10-23 0.4.0 存储优化（第二项）：新增账号隔离的本地展示缓存，校园页面先渲染上次结果，再在后台请求并替换。覆盖课表（启动后即预热，主页“今日课程”不必等网络）、成绩、考试、校历、校园卡余额与流水（按时间范围和页码）、考勤流水（按页码）、学籍档案、体测学年与分学年成绩、全校课程学期与查询结果（按学期和关键词）、思源学堂课程与各课程活动（按课程）、图书馆楼层与区域（按楼层）、场馆清单与预约记录、空教室选项与查询结果（按校区、楼栋、日期和节次）。图书馆座位、场馆时段、评教列表与预览、思源学堂活动详情不缓存，避免展示过期的实时状态或提交状态；请求失败时旧值仍留在页面上，同时显示错误提示。

账号隔离按用户要求补强：缓存目录按账号哈希分开；缓存写入不再由页面发起，而是由产生结果的后端查询在固定账号快照下写入，避免“查询在 A 账号发出、切换后才返回、却写进 B 账号”的竞态；读取只认当前活动账号；删除账号时删除对应缓存目录。Rust 新增账号隔离、删除单账号不影响其他账号、损坏条目按未命中处理的测试。

自动检查：前端 15 项测试、构建、格式检查通过；Rust 94 项测试、6 项联网探测（默认忽略）、Clippy（`-D warnings`）与 `cargo fmt --check` 通过。真实 App 验证“先旧后新”：把课表缓存里的一门课临时改成“缓存验证课程”，重启并在后端临时加入 4 秒延迟，首页约 2 秒时显示缓存中的旧值，延迟结束后替换为真实课程“人工智能”；验证后已移除临时延迟与日志。当前本机只保存了一个校园账号，未做真实的两账号切换；跨账号读写由目录隔离与后端账号快照保证，并由单元测试覆盖。

2026-10-23 Agent 工具面补齐与思源学堂作业提交：新增 11 个只读工具，Agent 与 MCP 当时提供 26 个校园工具，覆盖评教列表、学籍档案、思源学堂课程 / 活动 / 细节、图书馆楼层 / 区域 / 座位、场馆清单 / 时段 / 预约记录；分类同步到 MCP 页面。思源学堂新增唯一写工具 `campus_lms_submit`：`confirm=false` 时只读取活动并校验文件、返回课程 / 作业 / 截止时间 / 文件 / 文字预览，不上传也不提交；`confirm=true` 时先 `POST /api/uploads` 创建上传记录，向 `media.xjtu.edu.cn/upload/file/{id}` 以 multipart 上传文件，然后 `POST /api/course/activities/{id}/submissions` 提交 `{comment, uploads, slides, is_draft, mode, other_resources, uploads_in_rich_text}`。协议来自站点前端实际请求与 TronClass 客户端实现，没有照搬参考项目代码（参考项目的 LMS 只读）。文件安全策略：只允许常见文档 / 代码 / 媒体扩展名，拒绝 `.ssh`、`.xjtu-launcher` 等凭据目录和符号链接，单文件 100 MB、单次 200 MB、最多 10 个；网络中断或 5xx 时明确返回“提交结果未知”，不清空已上传文件、不自动重试；明确 4xx 拒绝时清理本次上传。已用真实账号验证上传（临时 1 字节文本文件，状态 ready 后删除）；未提交任何真实作业，正式提交与 MCP 预览留待用户验收。Rust 98 项测试通过、8 项默认忽略（含新增文件策略、上传地址、错误信息、请求校验测试），前端 15 项测试、构建、格式检查、Clippy 通过。

2026-10-23 思源学堂提交记录：新增只读工具 `campus_lms_submissions`，Agent 与 MCP 现有 27 个校园工具。数据来自 `GET /api/profile`（当前用户编号）与 `GET /api/activities/{id}/students/{uid}/submission_list`，小组作业改用 `/groups/{gid}/submission_list`；返回每次提交的分数、状态、文字内容、附件、提交时间，以及教师批改分数、批语与批改附件。协议由参考项目的只读实现核对后独立用 Rust 重写，没有复制其代码。真实账号已验证：一个未提交作业返回空列表，一个有提交记录的作业返回 1 条记录且字段可读；探测过程只打印数量与字段名，没有输出提交内容。Rust 99 项测试通过、9 项默认忽略。

2026-10-23 校园通知：参考项目的通知模块只作为行为参考，新增独立实现的 `notices.rs`。栏目是封闭列表（教务处教学通知 / 考试安排 / 课程安排 / 竞赛大创、学生处、研究生院培养工作、网络信息中心），只请求 `*.xjtu.edu.cn` 的 HTTPS 页面，不携带任何账号 Cookie；页面上限 2 MB、超时 20 秒、单次最多 50 条。解析兼容三种列表模板（`<span>` 日期、`[分类]` 前缀、`25 2026/06` 的拆分日期），只接受 `/info/` 或 `content.jsp` 的通知链接，按日期倒序返回标题、分类、日期与链接。新增只读工具 `campus_notice_channels` 与 `campus_notices`，Agent 与 MCP 共 29 个校园工具；`school_catalog` 中通知后端从 `pending` 改为 `public`，但页面仍未实现。已用真实网络读取全部 7 个栏目，均能返回 5 条最新通知；Rust 103 项测试通过、10 项默认忽略。真实 App 验证：重启后 MCP `tools/list` 返回 29 个工具，`campus_notices` 通过 MCP 取到教务处考试安排；`campus_lms_submissions` 在当前账号未保存思源学堂会话时返回“请先打开思源学堂页面完成登录”。

2026-10-23 评教工具：复用已有的 `school/evaluation.rs`（列表 `cxdwpj.do`、问卷 `cxwjzb.do`、选项 `cxxswjzbxq.do`、提交 `WspjwjController/addXsPgysjg.do`），新增 `campus_evaluations_preview` 与 `campus_evaluations_submit`。预览接受待评问卷编号列表（1–32 个）、统一评分档位（1–5，默认 2）、默认评语，以及 `comments`——按问卷编号覆盖评语，键就是 `campus_evaluations` 返回的问卷编号（序列化后的身份数组），可只给某些老师单独改评语，其余沿用默认值；该评语替换该问卷所有自由文本题。预览复用原有 `Manager`：草稿 15 分钟过期、最多 8 份，绑定账号与会话代次，返回每门课、每位老师、评分与最终评语。提交工具必须带预览返回的 `previewId`；`confirm` 缺省时只返回 `confirmRequired`，完全不触碰 `Manager`，带 `confirm=true` 才真正提交；结果不明时标记为未知且不自动重试。Agent 提示词要求先预览并如实复述课程、评分与每位老师的评语，只有用户明确要求提交才调用提交工具，且不得编造针对具体老师的负面评语，用户没有指定时用中性的默认评语。Rust 105 项测试（10 项默认忽略）、前端 15 项测试、Clippy、格式检查与构建通过。未提交任何真实评教；真实 App 中的预览与用户验收仍待进行。

2026-10-23 对话页可读性（按用户要求）：用户提问保持蓝色气泡，Agent 回复改为中性浅色块并加细边（有壁纸时用户为浅蓝、回复为半透明白，两者不再同色）。回复正文改为 Markdown 渲染：新增 `src/shared/markdown.ts`，用 `marked`（GFM、单换行成行）解析，再用 `dompurify` 过滤脚本、样式、表单、iframe 与图片，并去掉 `style` 属性；流式文本不进缓存，已完成的回复按原文缓存。链接不会在 webview 内导航，点击交给 `openUrl`（校园地址走校园窗口，其他地址用系统浏览器）。右侧新增轮次刻度：每条用户提问对应一条横线，当前阅读位置高亮，悬停显示该轮问题（最多 5 行），点击平滑滚到该轮；宽度不足 1040px 时隐藏。另修正流式输出总是把视图拉到底部的问题——只有读者本来就在底部时才跟随，点刻度跳到上面后不再被拽回。前端新增 `jsdom` 测试环境与 5 项 Markdown 用例（格式、换行、脚本 / 图片 / 样式过滤、`javascript:` 链接）；共 20 项测试，格式检查与构建通过。悬停预览已用临时样式在真实 App 截图确认，截图后已移除临时样式。

2026-10-23 课表自定义（按用户要求）：课表页支持“自建课程 + 改现有课程”。新增 `src-tauri/src/campus/timetable_custom.rs`，数据保存在应用数据目录的 `timetable-custom.json`，按账号范围与学期分组，写入走 `config::write_atomic`；删除账号时一并清除。学校课程没有自己的编号，因此用原始字段（名称、教师、地点、星期、节次、周次）的 FNV-1a 摘要作为这门课在本学期的稳定身份；改动只存“覆盖值”，课表缓存继续保存学校原始数据，输出时再合并，所以“恢复默认”总能拿回学校内容，学校那边刷新后覆盖也不会丢失。支持三种操作：保存（无 id 新增自建课程，`custom-` 前缀的 id 更新自建课程，其余更新学校课程覆盖）、隐藏（自建课程直接删除，学校课程移入 `hidden` 列表，页面底部可一键恢复）、恢复默认（删除覆盖与自建条目）。字段校验与课表解析共用 `campus::parse_weeks`：名称 / 教师 / 地点 ≤80 字、星期 1–7、节次 1–20、周次 1–60 且非空、颜色 0–5，每学期最多 500 条。

前端：`TimetableView.vue` 页头新增“添加课程”，课程块改为按钮（鼠标与键盘都能打开），点击打开 `TimetableEditor.vue` 表单（名称、教师、地点、周次文本、星期、节次、6 种颜色）；学校课程可“隐藏”或“恢复默认”，自建课程可“删除”，删除与恢复默认都先就地确认一次。周次文本由 `domain.ts` 的 `parseWeeks` / `formatWeeks` 处理，规则与 Rust 一致（`1-16`、`1-8,10-16`、`1-8单`、中文逗号）。颜色可选后覆盖按课名生成的色相。`edit_timetable` 命令应用改动并直接返回合并后的课表；`cache_read` 读取课表缓存时同样合并本地改动，重启后首屏不会先闪出学校原版再刷新。

Agent 与 MCP：新增 `campus_timetable_customizations`（列出本学期的覆盖与自建课程，含原始值对照）与 `campus_timetable_edit`（保存 / 隐藏 / 恢复）。编辑工具默认 `confirm=false`，只返回 `before` / `after` 和一句说明，不写文件；只有用户明确同意后才带 `confirm=true`。Agent 提示词要求先查 `campus_timetable` 拿课程 id、不替用户猜测字段、先复述预览再等确认。这两个工具同时出现在本机 MCP；界面上的课表编辑不经过 Agent。真实 App 中的编辑器外观与保存链路待用户验收。Rust 113 项测试（10 项默认忽略）、前端 24 项测试、Clippy、格式检查与构建通过。

README 的 `docs/screenshots/mcp.png` 与 `mcp-tools.png` 仍是 14 个工具时的截图，新工具面验收后再重拍；在重拍前不要用它们判断工具数量。Agent / MCP 预览真实作业前，需先在应用内打开思源学堂完成登录，确保账号的 `sites.lms` 保存了会话；否则工具会提示“请先打开思源学堂页面完成登录”。

2026-10-24 登录探测与 WebVPN 落地（按用户反馈）：校园网下部分用户被带到 WebVPN 登录，另有人点“登录”后报“未收到预期的校园认证页面”。

探测：`network::probe` 原本要求考勤入口 302 到特定地址，或 200 页面同时含“西安交通大学”和“统一身份认证 / 考勤”，5 秒超时即回退 WebVPN；这与侧栏自检 `campus::reachable`（任何 <500 状态都算可达、10 秒预算）不一致，会出现自检说校园网可用、登录却走 WebVPN。现在两者统一：目标服务返回任何 <500 状态即直连，只有 5xx 或传输失败才回退；传输失败重试一次，每次 6 秒。

WebVPN：CAS 登录成功后 WebVPN 会先落在自己的门户页，旧代码靠页面含写死的 `西安交通大学WebVPN - 资源站点` 判定认证完成，学校改版或文案变化就会落到通用错误。现在不再匹配页面文案：在已经拿到 CAS 表单之后回到 WebVPN 主机的成功页面，就切到校园步骤，并用校园入口的实际响应验证 VPN 会话；如果代理把请求打回自己的登录页，明确提示“WebVPN 认证未完成”。其他非 CAS 落地页的错误会带上主机名，便于用户反馈定位。

Rust 114 项测试（10 项默认忽略）、Clippy（`-D warnings`）与格式检查通过。未用真实凭据做端到端验证：直连判定需要校园网环境，WebVPN 门户页需要真实账号登录，两项都待用户用受影响账号在开发版中实测。

2026-10-28 Windows 用户仍报“未收到预期的校园认证页面”的排查：这条不带主机名的原文只可能来自 **0.3.3 及更早**的客户端；0.4.0 起（`fad8306`）错误信息带上了落地主机名，WebVPN 判定也从写死文案改为结构化判断。也就是说，0.5.1 不会显示这条旧文案，继续收到它说明用户仍在运行旧版，需要先拿到 0.5.1 安装包（Windows 自动更新尚未实机验收）。同时补掉 WebVPN 步骤的剩余落地分支：门户除了回到自己的首页，也可能直接转发到映射后的校园站点；以前只有“门户首页 + 已见到 CAS 表单”才算认证完成，映射到校园主机时会落到通用错误。现在 `vpn_ready` 同时接受这两种落地，仍要求 HTTPS、443、无用户信息，并要求主机与所选学历对应的校园域一致；换票回调也不再依赖当前步骤，先在任一页面识别。新增单元测试覆盖门户、映射校园页、学历不匹配、401 与 HTTP 降级；Rust 120 项测试通过，`cargo fmt --check` 通过。真实账号的 WebVPN 端到端与 Windows 实机仍未验证。

同日核对了登录页的验证码与两步验证链路。图片验证码：连续 3 次失败后进入验证码阶段，取 `/cas/captcha.jpg`（实测返回 80×25 JPEG，支持 png / jpeg / webp），提交时随账号密码一起发送；失败后自动换图，验证码会保留到短信验证完成。短信两步验证：`mfa/detect` 拿 `state` / `need`，需要时 `initByType/securephone` 取 `gid` 与脱敏手机号，`send` 发送、`valid` 校验，之后带 `mfaState` 重投密码；另有安全验证页（`secState`）分支。新版 CAS 页面仍解析出 `mfaEnabled=true`，检测保持开启。将 `valid` 的判定改成与参考实现一致：只有明确返回 `status` 且不是 2 才算失败，缺少 `status` 不再误报“验证码未通过”。未支持用短信动态密码代替密码登录（只走“密码 + 两步验证”）。真实短信验证仍未用真实账号执行。Rust 115 项测试通过。

按用户决定加入“信任本设备”：登录表单在“保存账号密码”下方新增同名开关（默认开启），登录时把选择带到 `trustDevice`，只在二次验证时以 `trustAgent=true/false` 提交；没有要求二次验证时不发送该字段，与参考实现一致。设备可信依赖稳定的 `fpVisitorId`，原本每次登录随机生成，学校无法记住设备；现在应用数据目录下保存 `device-id`（32 位十六进制，首次需要时生成并复用），账号登录、自动重连与各服务直连共用，文件不含个人信息，写入失败只表示设备不会被记住。自动重连不改变用户的信任选择。

2026-10-24 最小化桌宠（按用户确认的 v4 原型实施）：主窗口最小化后出现独立浮动窗口，关闭窗口仍是关闭。

窗口：新增 `src-tauri/src/features/pet_desktop.rs`，启动时按需创建隐藏的 `pet` 窗口（336×200，无边框、透明、无阴影、置顶、不占任务栏、接受首次鼠标点击），轮询主窗口的 `is_minimized()`（250ms）决定显示或隐藏；主窗口关闭时一并销毁，避免隐藏窗口留住进程。点击横条还原主窗口；拖动通过 `startDragging()` 交给系统，位置先暂存、停止拖动 700ms 后写回配置，并按当前显示器工作区夹取。桌宠窗口只注册自己的命令：读取自身设置与通知、还原主窗口、打开设置、切换只保留桌宠、预览；其余命令仍由 `main_only` 保护。

桌宠：内置四张社区 Codex Pet 精灵图（`src/assets/pets/`，v1 / v2 图集），按 192×208 单元格、0.45 缩放，用 `translate3d` 位移播放待机 / 挥手 / 跳跃，避免逐帧重绘大图。图集每行末尾有空单元格，直接播放会让桌宠周期性消失；加载后用 canvas 逐格检测非透明像素，只循环实际有内容的帧，修复“一闪一闪”。素材旁放了 `NOTICE.md` 逐项署名，MIT 不覆盖这些仅限非商业使用的素材；README、AGENTS 已同步。

横条：固定 320×40、字号 12，长通知省略；三种材质（玻璃 / 深色玻璃 / 纯白）。浮动窗口里的 CSS 只能做半透明与高光，无法模糊桌面背景，真正磨砂需要系统级效果，暂未引入。横条只显示通知，不放设置入口。

快捷设置：双击桌宠弹出「你想打开设置吗？」气泡，金色「确认」进入菜单，可切换「只保留桌宠」或打开应用设置。macOS 上不抢焦点的浮动窗口可能不合成 click 事件，菜单动作改在 pointerup 上按 `data-action` 处理。配置写入后通过 `pet-config-changed` 同步给主窗口，避免主窗口保存旧配置时覆盖。

设置：应用设置新增「桌面宠物」页，含最小化显示、四只角色、横条风格、只保留桌宠、台词气泡、通知来源与预览；预览会在不最小化主窗口时直接显示桌宠。

通知：新增内存通知列表（上限 40）。校园通知每 20 分钟轮询公开栏目，首次运行只把现有链接记为已读（保存在应用数据目录 `pet-seen.json`），之后按链接去重推送；Agent 完成 / 出错在运行时推送；应用更新检查发现新版本时推送。插件更新提示尚未接入（市场更新只在该页面打开时检查）；上课提醒暂不可用——课表只有节次、没有上课时间，设置页明确标注，避免编造时间。

验证：Rust 115 项测试、前端 24 项测试、Clippy（`-D warnings`）、`cargo fmt --check`、Prettier 与构建通过。真实 App：最小化后桌宠按保存位置出现，还原后隐藏；点击横条还原主窗口；双击 → 金色确认 → 菜单可用；只保留桌宠可隐藏横条；打开应用设置会还原并切到桌面宠物页；拖动后位置写回配置；关闭主窗口进程退出。未验证：真实校园通知 / Agent / 更新通知的展示、Windows、桌面背景的真实模糊；桌宠素材的最终审美由用户验收。

2026-10-24 页面标签底框（按用户要求做成设置项）：之前试验过的“每个标签各自浅色圆角底框”保留为可选项 `pageTabSurfaces`，默认关闭，在「应用设置 → 外观与交互 → 页面标签」中开启。开启后 `PageTabs` 的未选中标签使用正文色 + 字重 500 和浅色圆角底框：壁纸模式下为半透明白，普通页面为白底细边；选中标签保持原来的强调胶囊并加粗。关闭时外观与之前完全一致。浏览器式标签条、文字光晕等被否定的方案没有保留。

2026-10-24 校园入口修复与主页通知（按用户反馈）：三处问题。

1. 思源学堂显示“请升级浏览器”：校园网页窗口沿用了带 `XJTU-Launcher/0.1` 的 UA，TronClass 判定为不支持的浏览器。新增 `network::BROWSER_AGENT`（按平台的标准 Chrome UA），只给校园网页窗口使用；后端 API 仍用原 UA。真实账号打开思源学堂，标题为「首页 - 思源学堂2.0」。
2. 图书馆快捷入口打不开：`lib.xjtu.edu.cn` 已无 DNS 记录，改为 `https://www.lib.xjtu.edu.cn`。四个入口逐一在真实 App 打开验证：一网通办、教学管理系统、思源学堂2.0、西安交通大学图书馆。
3. 主页默认内容：新增「教务处通知」分区，通过新命令 `campus_notices` 读取公开栏目 `dean`（教务处教学通知，20 条）。主页在有课程或快捷入口时改为左右两栏：左侧堆叠今日课程与校园快捷入口，右侧是教务处通知 feed（最高 620px，单列、完整标题、日期在左、分类胶囊筛选可横向滚动、卡片内滚动并带底部渐隐），点击在校园窗口打开原文；窗口较窄时自动退回上下排列。默认主页分区改为问候 / 时钟 / 今日课程 / 校园快捷入口 / 教务处通知；「我的插件」默认关闭，但仍可在主页主题里开启。`widgets` 允许 `notices`，上限 4。当前用户配置已同步为新的默认分区。Rust 116 项测试、前端 24 项测试、Clippy、格式检查与构建通过。

2026-10-24 0.5.0 第一批（按用户反馈）：

1. 添加账号：学校 CAS 可能在密码提交后返回一个无需输入的确认页。旧实现由表单监听自动继续，但 busy 状态可能尚未释放，导致残留一个需要手动点的「继续」按钮。现在由登录状态机在提交后自动继续（最多 2 次），失败时才保留「继续登录」兜底；新增前端测试。
2. 更新：新增可配置的镜像更新源（「应用设置 → 软件更新 → 更新源」），留空继续使用内置地址；配置保存时拒绝账号密码。发布说明在设置页和新的更新弹窗中按 Markdown 渲染；启动检查发现新版本会弹出说明，侧栏出现「发现新版本」入口，点击可重新打开弹窗并下载更新。镜像需要同时提供安装包和改写下载地址的 `latest.json`，见 RELEASING.md。未用真实更新包验证弹窗与下载链路。
3. 主页：修复同时开启多个分区（尤其是插件与通知）时，卡片的 CSS `order` 把它们挤出预期网格位置的问题。两栏通知布局改为显式网格单元格，插件固定在下一行；网格启用 dense 自动填充并给卡片补上 `min-width: 0`。「主页主题」新增「显示顺序」，可上移/下移今日课程、快捷入口、教务处通知与我的插件。Windows 上的实际表现仍待测试机确认。

2026-10-24 0.5.0 登录方式（按用户要求）：登录页改为「账号密码 / 手机号 / 扫码登录」三选一，沿用现有分段标签与表单样式。手机号登录走 CAS 的手机动态码：`/cas/passwordlessTokenSend` 发送（同一会话、60 秒冷却），`submitPasswordlessToken` 提交手机号与 4–8 位动态码，图片验证码共用 `/cas/captcha.jpg`。扫码登录走 CAS 的 `/cas/qr/qrcode` 取 PNG，前端每 1.5 秒轮询 `/cas/qr/comet`，授权后用 `currentMenu=3`、`submitQrCodeKey` 提交。两种方式都进入同一个登录状态机，后续 MFA / 身份选择 / 账号保存与密码登录一致；账号用户名分别记为手机号或扫码返回的 userId，手机号与扫码均不保存密码。该二维码是学校统一认证的扫码登录（移动交通大学 App），不是单独的微信 OAuth；界面文案允许微信扫一扫打开学校登录页时使用。手机号与扫码登录尚未用真实账号完成验证，待用户验收。

2026-10-25 侧栏宠物重绘（按用户批准的概念稿）：六只保留原名与性格，改成独立配色的矢量形象——嘻嘻（薄荷绿嫩芽）、安安（奶油猫，闭眼与铃铛）、娇娇（樱粉兔，蝴蝶结）、彤彤（熊猫，黑眼圈与竹叶）、哒哒（鹅黄小鸡，呆毛与橙喙）、雪雪（冰蓝雪精灵，雪花与围巾）。`PetArt.vue` 按 `data-pet` 输出各自图形，`pet-art.css` 用 `--pet-*` 变量定义每套配色；侧栏的呼吸、检测倾斜、成功跳跃、异常摇头、思考小点与星光动画保持不变，安安和雪雪本来就是闭眼造型，不参与眨眼。设置里的宠物选择器同步使用新形象，40px 与侧栏 56px 均确认无裁切。

2026-10-25 直连会话初始化（按用户反馈）：校园卡、体测只接受直连，原来的启动自检会在后台用保存的密码建立 `directCookies`，但结果没有同步给界面，所以仍显示“需直连”，点开时又重复登录一次。现在 `App.vue` 在账号就绪（启动读到账号、登录成功或切换账号）后调用 `ensureDirectSession()` 预热，成功后更新账号的 `directSession`；`check_network` 也返回 `directSession`，自检在后台建立的会话会直接反映到界面，无需额外读取账号。`ensureDirectSession` 按 `force` 复用并发请求；Rust 的 `refresh_direct_session` 新增 `force` 参数，并用 `AppState.direct_lock` 串行化登录：已有直连 Cookie 时非强制调用直接返回，查询发现失效时才强制续期。预热失败（未保存密码、验证码、手机验证等）保持静默，点开工具仍会重试并显示原因。思源学堂、图书馆、场馆等站点会话各自是独立登录，继续按需建立，不在启动时批量发起。自检成功后还会重试启动时失败的课表请求，避免校园会话刷新了但首页仍停在错误状态。

验证：Rust 119 项测试（10 项默认忽略）、前端 29 项测试、Clippy（`-D warnings`）、`cargo fmt --check`、Prettier 与构建通过。真实 App 重启后打开畅行校园，校园卡与体测显示“可用”；并发预热去重与失效后的强制续期由新增前端测试覆盖，未用无 `directCookies` 的新账号观察首次预热，也未等待直连会话自然过期做实机续期。

2026-10-25 更新镜像临时 HTTP（P0，按用户要求）：镜像还没有域名和证书，因此内置更新地址写死为 `http://8.152.100.169/xjtu-launcher/latest.json`，用户不需要配置，界面也不额外提示。`features/updates.rs` 增加 `DEFAULT_ENDPOINT` 兜底常量并移除运行时的 HTTPS 强制检查；`core/config.rs`、`AppUpdateSettings.vue` 和 `tools/prepare-release.mjs` 允许 HTTP(S)，仍拒绝账号密码、非法协议和坏 URL；发布工作流把地址写死，构建日志保留 P0 提示。服务器 nginx 新增 `/xjtu-launcher/` 静态路径，`latest.json` 放根目录，各版本安装包放 `v<版本>/`。安装包仍由 minisign 校验，但 HTTP 清单可能被篡改，存在降级或拒绝服务风险。迁移条件、代码位置与退出步骤记录在 [P0.md](operations/P0.md)；拿到域名后必须切回 HTTPS，并恢复三处 HTTPS-only 校验。未用真实更新包验证 HTTP 检查与下载。

2026-10-25 0.5.0 发布与镜像上线：当时的版本分支推送后以 `v0.5.0` 标签触发签名构建，三个平台全部成功，Release 曾发布并标记 Latest。随后发现 0.5.0 无法启动，GitHub Release、`v0.5.0` 标签和镜像上的 `v0.5.0/` 与 `latest.json` 已全部撤回，改由 0.5.1 发布；撤回期间 `latest.json` 返回 404，0.4.0 客户端检查更新会报错。首次触发因 `package-lock.json` 仍是 0.4.0 被版本一致性检查拦下，补齐后重新打标签才通过；今后升版本要同时改四处。发布资产按 GitHub 提供的 `sha256` 校验后上传到 `8.152.100.169:/srv/xjtu-launcher/public/v0.5.0/`，镜像 `latest.json` 的下载地址改为镜像自身，签名保持不变。验证：镜像清单返回 `200 application/json`，安装包支持 `Range`，从镜像完整下载 Windows 安装包哈希与 GitHub 一致；未用真实 0.4.0 客户端走一遍「检查更新 → 下载 → 安装」。GitHub 在本机直连约 7 KB/s，最终经本机代理分片下载完成。当时的版本分支已从发布提交创建，版本号同步为 0.5.1。

2026-10-25 修复 0.5.0 无法启动（用户反馈 Windows 打不开）：Tauri Updater 在 release 构建中拒绝非 HTTPS 端点，`plugins.updater` 反序列化失败后插件初始化中止，进程在开窗前退出；debug 构建只警告，因此开发时未暴露。用 0.5.0 的 macOS 安装包内的二进制复现，报 `PluginInitialization("updater", ...secure protocol like https)`。`tools/prepare-release.mjs` 现在仅在端点为 `http:` 时写入 `dangerousInsecureTransportProtocol: true`，切回 HTTPS 后自动不写；`npx tauri build --no-bundle` 生成的 release 二进制实测可正常启动且不产生 panic 输出。0.5.0 的 macOS / Windows 包均受影响，已安装用户无法自动更新，只能手动安装 0.5.1。

2026-10-25 0.5.1 发布：修复 0.5.0 启动缺陷后重新打 `v0.5.1` 标签构建，三平台成功；发布前先下载 macOS 更新包实跑，确认进程正常驻留、无 panic，`sha256` 与 Release 记录一致后才发布并标记 Latest。资产按 GitHub `sha256` 校验后上传到镜像 `v0.5.1/`，`latest.json` 指向镜像并附 Release 说明；完整下载 Windows 安装包哈希一致，`Range` 与 `Content-Type` 正常。README 下载链接已切到 0.5.1。0.4.0 → 0.5.1 的真实升级链路仍未实机走通（0.5.0 已安装用户也只能手动重装）。

2026-10-29 MCP / Agent 工具面收敛（按用户要求“函数太多，透出太复杂”）：把 33 个校园工具按领域合并为 14 个，只读查询用 `action` 参数选择具体能力——`campus_timetable`（current / customizations）、`campus_academic`（terms / grades / exams / calendar / profile / courses）、`campus_attendance`（streams / records）、`campus_card`（balance / transactions）、`campus_fitness`（overview / score）、`campus_classroom`（options / rooms）、`campus_evaluation`（list / preview）、`campus_notices`（channels / list）、`campus_lms`（courses / activities / activity / submissions）、`campus_library`（floors / areas / seats）、`campus_venues`（list / slots / orders）。三个写工具 `campus_timetable_edit`、`campus_evaluations_submit`、`campus_lms_submit` 保持独立，便于在 MCP 页面单独关闭写能力而不影响同领域的只读查询。旧工具名不再出现在 `tools/list`，但 `tools/call` 仍接受旧名并自动补上对应 action；配置里的 `mcpServerDisabledTools` 在加载时按“旧名 → 合并后工具”迁移，一个旧只读工具被关闭会隐藏整个领域，属于偏保守的取舍。前端工具行标签按工具名 + action 显示具体查询。Rust 123 项测试、前端 29 项测试、构建、Clippy（`-D warnings`）与格式检查通过；未在真实 App 中逐项调用合并后的工具，MCP 工具截图仍是旧工具面，需在验收后重拍。

2026-10-29 修复 macOS 0.5.1“已损坏，无法打开”（用户反馈）：从更新镜像取回 0.5.1 的 `aarch64.app.tar.gz` 解包检查，`codesign -dv` 显示 `flags=0x20002(adhoc,linker-signed)`、`Info.plist=not bound`、`Sealed Resources=none`——二进制只有链接器签名，应用包本身从未签名，`codesign --verify --deep --strict` 报“code has no resources but signature indicates they must be present”，Gatekeeper 因此判定应用损坏。修法是让 Tauri 在打包后对 bundle 做 ad-hoc 签名：发布工作流新增 `APPLE_SIGNING_IDENTITY: ${{ secrets.APPLE_SIGNING_IDENTITY || '-' }}`，没有 Developer ID 密钥时用 `-`（ad-hoc），后续配好证书密钥会自动改用真实身份。本地执行 `APPLE_SIGNING_IDENTITY=- npm run tauri -- build --bundles app --target aarch64-apple-darwin` 后，Tauri 对二进制与 bundle 各签一次，`codesign --verify --deep --strict` 通过（“valid on disk”“satisfies its Designated Requirement”），封条为 `Sealed Resources version=2`；`spctl` 仍拒绝，符合预期——ad-hoc 不等于 Developer ID 或公证，首次打开只会从“已损坏”变为“无法验证开发者”，需要右键 →「打开」。Windows 包不受影响。0.5.1 的既有安装包无法自愈，README 给出 `codesign --force --deep --sign -` 加 `xattr -dr com.apple.quarantine` 的临时处理；尚未重新构建发布，需要新的 macOS 包才能让下载到的用户不再遇到此问题。

2026-10-30 0.5.2 发布与 0.5.1 撤回（按用户要求“删除 0.5.1，发布新的”）：版本号同步到 0.5.2（`package.json`、`package-lock.json` 两处、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json`），推送当时的版本分支与 `v0.5.2` 标签。发布前用真实发布配置（HTTP 更新端点、`dangerousInsecureTransportProtocol`、ad-hoc 签名）在本地构建 macOS arm64：dmg 校验通过，包内应用 `codesign --verify --deep --strict` 通过，启动 `XJTU Launcher.app/Contents/MacOS/xjtu-launcher` 存活 10 秒且无错误输出。工作流三个平台成功；新增的 macOS 启动冒烟检查在 arm64 与 x64 两个任务中均通过——构建后直接启动真实包并确认 10 秒内存活，防止再次发布 0.5.0（插件初始化退出）或 0.5.1（包未签名）这类无法启动的版本。下载发布资产复核：arm64 与 x64 更新包的签名均有效、`Info.plist` 版本为 0.5.2，arm64 原生启动与 x64 在 Rosetta 下启动都存活 10 秒；两个 dmg 的 `hdiutil verify` 与包内签名通过；全部资产 sha256 与 GitHub 摘要一致。`v0.5.2` 已发布并标记 Latest，`v0.5.1` 的 Release 与标签已删除。镜像上传全部资产到 `v0.5.2/`、删除 `v0.5.1/`，`latest.json` 改写为本镜像地址并带上发布说明；从镜像完整下载后 sha256 与本地一致，清单返回 200 / application/json，安装包支持 Range。限制：ad-hoc 签名不等于 Developer ID，首次打开仍提示“无法验证开发者”；Windows 构建成功但没有可用的真机启动验证；HTTP 镜像仍是 P0；未用真实 0.4.0 客户端走完整升级链路。

2026-10-30 分支与发版流程调整（按用户要求）：`main` 只接受 `dev` 的 PR，GitHub 规则 `main-protection` 禁止直接推送与删除 / 强推，只允许 merge 提交，并要求 `dev-only`、`tested-label` 与三平台 `desktop` 检查通过。功能与版本分支使用独立命名；0.6.0 从当时的版本分支开始。`dev` 保持为测试集成分支，测试人员验证后在 PR 上添加 `tested` 标签。`release.yml` 改为 `main` 推送自动发版：先检查版本记录与是否已有正式 Release，同版本跳过；再跑 Linux 测试与 Clippy，三平台串行构建并做 macOS 启动冒烟，最后由 `publish` 校验 9 个资产与 `latest.json` 的 6 个平台后再发布并标记 Latest。失败时保留草稿可续跑；版本记录文件直接作为 Release 正文。镜像仍需手动上传，因为 GitHub 没有服务器凭据。当前版本号仍为 0.5.2，0.6.0 的功能开发尚未开始。

2026-11-05 回放截取插件（按用户要求“把它作为一个插件集成”）：决定做成内置插件 `cn.xjtu.ppt-capture`（`page.type = pptCapture`），独立侧栏入口、可启停、随 App 发布；不放进畅行校园页，也不开放给远端或第三方插件。完整方案、截取流水线、尺寸预算与分阶段验收见 [回放截取插件方案](features/PLUGIN_PPT_CAPTURE.md)。本轮只落地后端：`school/lms.rs` 新增 `ReplayVideos` / `ReplayVideo` 与生产方法 `replay_videos(activity)`（活动详情 → `player-url` token → RMS `embed-token` → `captures`），只接受 `https://review-class.xjtu.edu.cn` 的预签名地址，bearer 与完整地址不写日志；新增命令 `lms_replay_videos`（不缓存）与前端 `bridge.lmsReplayVideos`。真实账号探针取到 1 路 959,865,065 字节的 INSTRUCTOR 视频，Range 返回 206、CORS `*`、无 Content-Type。尚未创建插件清单与页面，也未加 CSP `media-src`、导出落盘命令；页面视觉未获准，必须先出参考图。Rust 141 项测试、前端 61 项测试、`vue-tsc` 与改动文件格式检查通过。

2026-11-05 回放截取插件落地（按用户要求“插件直接加，你应该知道加在哪里”）：补齐 `plugins/cn.xjtu.ppt-capture/plugin.json`（`include_str!` 编入内置清单）、`Page::PptCapture` 与保留 ID 校验（外部清单声明该类型直接拒绝）、`plugins/manifest.rs` / `market.rs` 的内置数量测试、`App.vue` 的 `Presentation` 侧栏入口与页面路由。新增 `PptCaptureView.vue`（选课 → 选回放 → 播放 → 按 1.5 秒跳转采样 → 灰度签名去重、空白帧跳过 → 框选 → 缩略图挑选 → 导出）、`src/features/plugins/capture/frames.ts` 与 `src/features/plugins/capture/export.ts`（手写 PDF / store ZIP，不新增依赖），移植自 MIT 的 XJTU-PPT-Capture-Extension v2.5.2，派生文件已加版权头并登记到新建的 `THIRD_PARTY_NOTICES.md`。后端新增 `save_export`（base64 → `write_atomic`，256 MB 上限，仅主窗口），CSP 增加 `media-src https://review-class.xjtu.edu.cn blob:`。Rust 141 项测试、前端 66 项测试、Clippy `-D warnings`、`vue-tsc` 与改动文件格式检查通过；页面视觉未经参考图批准，属于用户明确要求下的直接落地，仍需验收；真机截取、PDF / ZIP 打开、账号切换清空与 Windows 端均未验证。

2026-11-08 侧栏重组（按用户要求）：主导航改为「主页 / Agent / 社区 / 畅行校园 / 工作台」，删除仅供调试的「组件」入口；畅行校园固定在社区下方并改用 `MapPinned` 图标，仍跟随插件启用状态；「资料库」从畅行校园的学习分组移到工作台，旧的 `campus.lastSection = localLibrary` 落到课程资料。设置分区顺序改为「外观与交互 / 主页 / 桌面宠物 / 插件服务 / 存储 / 软件更新」，软件更新固定最后。工作台的模型当天被用户推翻并重做为学期文件夹，见下条。

2026-11-08 官网与下载分发准备（按用户要求）：新建 `website/` 纯静态单页，包含首页、功能、下载、安装与 SHA256 校验，纯白、系统字体、无构建步骤、无外部字体/脚本/统计。`downloads.json` 记录 0.5.2 三个安装包的版本、快照日期、大小与 GitHub 提供的 SHA256，平台主按钮按 UA 选择 macOS 或 Windows；安装包计划放阿里云 OSS，`base_url` 是唯一需要改的地址。域名 `xjtu-launcher.cn` 已注册并添加 A 记录指向 `8.152.100.169`，但 2026-11-08 04:00 的 whois 仍为 `clientHold`，四个公共 DNS 均未解析；新域名还未单独做 ICP 备案，服务器 SSH 登录方式也未提供，因此**尚未部署**，HTTPS 与 OSS 均未开始。部署、nginx、证书与 OSS 流程记录在 [官网与下载分发](operations/WEBSITE.md)。验证：Chrome 在 1440 px 与 390 px 宽度下无横向溢出，`node --check` 与 JSON 解析通过；未在真实服务器验证 nginx、证书与下载链路。

2026-11-08 官网部署与安装包自动上传（按用户要求“今天做完官网和下载源，不想每次手动传包”）：网站文件传到 `/srv/xjtu-launcher/site`，在宝塔 nginx 的 vhost 目录新增 `xjtu-launcher.cn.conf`，限流 zone 放进 `/www/server/nginx/conf/xjtu-launcher-limits.conf` 并由主配置 include，另在 IP 站点的 `/site/` 加了备案前的公网预览。`http://8.152.100.169/site/` 与带 `Host: xjtu-launcher.cn` 的本机请求都返回 200。**域名仍被阿里云拦截**：`http://xjtu-launcher.cn/` 返回 403 `Non-compliance ICP Filing`（`Server: Beaver`），说明该域名没有完成 ICP 备案；443 未监听，备案前也无法完成 Let's Encrypt 的 HTTP-01 验证。下载网关已装到 `/srv/xjtu-launcher/gateway` 并注册 systemd 单元，因缺 AccessKey 未启动；gateway.py 改成兼容服务器上的 Python 3.6。新增 `tools/upload-oss.mjs`：用 ossutil 把发布资产传到 `oss://xjtu-launcher/v<版本>/`，再按平台把 `latest.json` 的六个 URL 改写成 `https://xjtu-launcher.cn/download/v<版本>/<文件>` 并上传到 Bucket 根；`release.yml` 新增 `oss` job（需 `OSS_BUCKET` / `OSS_PUBLIC_BASE` 变量与 `OSS_ACCESS_KEY_ID` / `OSS_ACCESS_KEY_SECRET` Secret），上传成功后才发布草稿。验证：用假 `ossutil` 跑通 9 个资产的上传命令与 URL 改写，工作流 YAML 解析通过；真实 OSS、备案域名、证书、429 与更新器跟随 302 均未验证。

2026-11-08 OSS 下载保护（按用户要求“公共 Bucket 被盗刷流量就废了”）：明确不做公共读，Bucket `xjtu-launcher` 保持私有并开启阻止公共访问，安装包只通过官网 `/download/` 获取。新增 `tools/oss-gateway/`：无第三方依赖的 Python 签名服务，监听 `127.0.0.1:8787`，把 `v<版本>/<文件名>` 换成 60 秒有效的 OSS 地址并返回 302；nginx 用 `limit_req` / `limit_conn` 按 IP 限制 12 次/分钟、4 个并发，超出返回 429。签名算法与官方 `ali-oss` SDK 在相同 Expires 下生成的结果逐字一致；本地验证 `/healthz` 返回 200、合法路径 302、非法路径 404、外站 Referer 403。费用兜底：OSS 单链接限速 2 MB/s、预算告警与访问日志；如果要求账单不可能超，文档给出改走 ECS 内网代理的方案（同地域 OSS 内网流量免费，代价是 3.4 Mbps 出口）。未部署，限流未在真实 nginx 上验证，更新器跟随 302 也未实测。

2026-11-08 工作台重做为学期文件夹（按用户批准的设计稿，推翻当天的文件总览 / 按作业模型）：工作台不再维护私有文件库，直接读写 `xjtu-launcher-file/workspace/<账号>/` 下用户自己的文件夹。根目录是学期文件夹（如 `2026-2027 秋季学期`），其下是课程文件夹，用户可以在任意层级新建文件夹、在访达里改名 / 移动。学期由思源学堂 `academic_year` 与 `course_code` 前 8 位学年加第 9 位学期推断，无法推断时按开课月份回退（8–12 月与 1 月为秋、2–7 月为春），推断不出就不建学期，不伪造。课程身份是课程编号（`subject_code`，缺省用 `code`），写入课程文件夹内的隐藏 `.xjtu-course.json`；`ensure_course_folder` 先按编号查找已有课程文件夹，找到就沿用用户的位置并只刷新编号与原名，所以改名和在学期之间移动都不会被重建或覆盖。`state/workbench/<账号>.json` 保存本学期课程与作业清单以及同步时间，作业不落成文件。新增 `workbench/mod.rs`，命令为 `workbench_overview` / `_folder` / `_create_folder` / `_import` / `_update` / `_delete` / `_open` / `_reveal` / `_sync` / `_submit_preview` / `_submit`，全部经 `main_only` 校验、路径拒绝越出工作区根目录。旧 `index.json` v1 的扁平文件在首次读取时按原文件名搬到 `未归类/`，核对大小后改写索引；`library.rs` 与 `CampusLocalLibrary.vue` 删除。前端 `WorkbenchView.vue` 按获准稿重写：标题后显示学期、课程数、文件数、未交数与同步时间，右侧文件树可展开 / 收起，中间按选择在学期课程卡片与作业清单 + 文件列表之间切换，支持新建文件夹、添加文件、打开、在访达中显示、删除前确认，以及作业行的提交（已截止不显示入口，结果不明不自动重试）。验证：Prettier、`vue-tsc`、前端 78 项测试、`cargo fmt --check`、Clippy（`-D warnings`）、Rust 146 项测试（含 `workbench/mod.rs` 6 项）通过。macOS 开发版用真实账号实测：同步出 `2026-2027 秋季学期`、10 门课程与 11 条作业，课程卡片计数、新建文件夹、旧文件迁移与真实作业的提交预览都正确；**没有执行正式提交**，改名 / 移动后的识别、切号隔离、添加与删除文件、Windows 均未验证。

2026-11-08 工作台卡片跟随壁纸透明度、课程编号去掉学期码（按用户反馈）：工作台里原本只有外层容器用 `--panel`，课程卡片、搜索框、输入框、表头、预览块和树节点悬停仍是 `--surface` / `--surface-subtle` 的不透明白块，壁纸下像贴上去的贴片。现在卡片与容器同用 `--panel` / `--panel-border`，搜索与输入框改用 `--control-bg` / `--control-border`，表头与预览用 `--control-bg-subtle`，悬停用 `--surface-hover`；壁纸下把工作区内的 `--border` 换成半透明深色，选中树节点改用 `--accent-tint`。课程编号前 9 位是学期码（`202620271`），工作台已按学期分组，新增 `displayCourseCode` 去掉这个前缀，卡片和课程页显示 `COMP45010502` 这类课程号；`src/domain.test.ts` 覆盖有 / 无前缀与空值。验证：Prettier、`vue-tsc`、前端 80 项测试、`cargo fmt --check`、Clippy（`-D warnings`）、Rust 147 项测试通过；macOS 开发版在「透亮」档（面板 40%）下确认卡片、表头与选中态跟随壁纸，课程编号显示为 `COMP…`。

2026-11-08 畅行校园的学期标签统一（按用户反馈“很多部分没有搞学期区分”）：思源学堂的 `term` 字段通常为空，之前课程按 `year · term` 分组，整学年混在一起；`lmsOverview` 的学期字段与每条待办 / 课程资料的 `semester` 也只有 `2026-2027`。后端新增 `course_semester_label`，优先用已经推导好的 `termLabel`（`2026-2027 秋季学期`），没有才退回 `year · term`；`overview` 的总标签与逐条标签都改用它。前端 `LmsCourse` 补上 `termLabel`，`CampusLms` 按它分组并按学年 + 秋 / 春 / 夏排序，待办与课程资料的副标题于是显示完整学期。成绩、考试、全校课程原本已有学期选择器，本次未改。验证：Rust `lms` 15 项测试（新增 `semester_labels_prefer_the_derived_term`）、全量 147 项、前端 80 项、`vue-tsc`、Clippy 与格式检查通过；未在真实账号下重新打开思源学堂 / 待办 / 课程资料逐页确认。

2026-11-08 工作台作业提交与思源学堂 MCP 工具（按用户要求“下一步是实现作业上传，以及 syxt 各种 MCP 透出工具”，范围确认为：提交到思源学堂、待办与课程资料、课程资料下载、作业提交增强）：工作台的提交弹窗允许不选文件、只交文字，`workbench_submit_inner` 不再提前要求文件，由 `Homework::validate` 的“文件或文字至少一项”统一把关；预览返回新增 `canSubmit`，已截止且不允许补交时「确认提交」按钮禁用；提交成功后后台重新同步一次作业清单，使「未交 / 已交」跟随学校状态，同步失败不回滚已成功的提交。后端新增 `submission_blocked`，`homework_submit` 在上传附件之前就拒绝已截止且 `is_resubmit_open=false` 的活动（草稿除外），避免留下孤立上传。MCP / Agent 侧：`campus_lms` 增加 `action=overview`（本学期待办与课程资料，附件带 `upload` 编号）；新增只读工具 `campus_lms_download`，把附件存进可见下载文件夹，文件名只取最后一段并自动加 ` (2)` 序号，不接受任意路径；`campus_lms_submit` 的说明补上“可只交文字、最多 10 个文件 / 单个 100 MB / 合计 200 MB、已截止会在上传前拒绝”。同时修复一个真实缺陷：账号处于 WebVPN 模式时，附件 302 指向 `media.xjtu.edu.cn`，旧代码只接受直连地址，下载直接报“附件地址不受支持”；现在按模式把媒体地址映射进 WebVPN，并在解码后仍校验精确来源，下载客户端也带上校园会话 Cookie。验证：真实账号经本机 MCP 实测 `campus_lms` `overview`（`2026-2027 秋季学期`、9 条待办、37 个附件）、`campus_lms_download`（53199 字节，重名生成 ` (2)` 副本）与 `campus_lms_submit` 的文字预览（`canSubmit=true`、`submitCount=0`，未上传）；**没有执行任何真实作业提交**，MCP 与工作台两条路径的正式提交仍待用户验收。Rust 148 项测试、前端 80 项、`vue-tsc`、Clippy 与格式检查通过。

2026-11-08 OSS 下载与更新源（按用户要求“配置 OSS”“更新源也配置成这个”）：私有 Bucket `xjtu-launcher`（北京）启用两个最小权限 RAM 用户——`xjtu-launcher-gateway` 仅 `oss:GetObject`（密钥在服务器 `/etc/xjtu-launcher/oss.env`，`640 root:www`），`xjtu-launcher-ci` 为 `GetObject + PutObject`（只写进 GitHub Secrets 与本机 ossutil 配置）。`xjtu-oss-gateway` 已 `enable --now`，nginx 的 `/download/` 与 `/latest.json` 反代到 `127.0.0.1:8787`，按 IP 限流 12 次/分钟、4 并发。v0.5.2 的 9 个发布资产上传到 `oss://xjtu-launcher/v0.5.2/`，`latest.json` 上传到 Bucket 根目录，六个平台地址改写成 `http://8.152.100.169/download/...`；`website/downloads.json` 的 `base_url` 改为 `/download/v0.5.2/`。备案期间域名不解析（权威 NS 无 A 记录，多个公共 DNS 为空），官网与更新继续用 IP：`8.152.100.169_80.conf` 临时加了 `/download/`、`= /latest.json` 反代与 `/site/` 的 `X-Robots-Tag: noindex`，`SITE_ORIGIN` 临时包含 `http://8.152.100.169`。更新源同时切到网关：`features/updates.rs` 的 `DEFAULT_ENDPOINT` 与 `release.yml` 的 `XJTU_UPDATE_ENDPOINT` 改为 `http://8.152.100.169/latest.json`，GitHub 变量 `XJTU_UPDATE_ENDPOINT` / `OSS_PUBLIC_BASE` 同步改为 IP 地址；0.5.x 客户端内置的旧路径 `/xjtu-launcher/latest.json` 由 nginx 精确匹配转发到网关，静态镜像保留回退。验证：匿名直连 OSS 403、伪造 Referer 403、网关密钥 PutObject 403、签名 302、跟随跳转 206、完整下载 24,236,014 字节且 SHA256 与 `downloads.json` 一致、同 IP 第 7 次起 429、`/latest.json` 与旧路径都返回 0.5.2 清单且平台地址指向 IP 网关。**未用真实旧版客户端验证「检查更新 → 下载 → 校验 → 安装」，下一版发版时才会真实执行 `release.yml` 的 `oss` job。**

2026-11-08 官网计数、日志、备份与导航（按用户反馈“下载次数没有增加”“方案点赞没有统计到”“导航栏点击下载跳飞了”）：下载量改为 GitHub Releases 历史值 + 网关的 `gateway-downloads.json`（只计不带 `Range` 的安装包 GET，`HEAD` / 续传 / `latest.json` / `.sig` 不计），由 site-api 相加后返回。点赞与下载都补了审计日志：`stats/likes.log`（每次投票 / 取消，加盐哈希前 8 位）、`stats/downloads.log`（计数、更新检查、拒绝的 Referer、非法路径）、`stats/stats.log`（启动、GitHub 抓取、快照），均按 5 MB 轮转保留 5 份；site-api 每 900 秒把 `likes.json` 与 `gateway-downloads.json` 复制到 `stats/backups/`，各留 192 份。点赞改成开关（再点取消，票数减一），身份从 IP 改为第一方 Cookie `xl_voter`：校园 NAT 下不同的人不会再被算成一票，Cookie 只存加盐摘要；同时修掉旧本地状态导致的假「已支持」。导航问题：`#download` 是 `div`，滚动偏移规则只写了 `section[id], main[id]`，吸顶导航把 64px 高的下载卡整块盖住；补上 `#download` 的 `scroll-margin-top: 72px`。验证：线上 `http://8.152.100.169/site/` 点击导航「下载 / 方向 / 项目」均停在 72px；两个独立浏览器配置分别投票显示 1 → 2，再点取消回到 0；下载 46 → 47 且日志同步记录；测试票与测试下载已清空。**尚未经过用户验收。**

2026-11-08 下载限流改为按浏览器配额（按用户反馈“校园里面这个限流策略太粗了”）：原来的 12 次/分钟、4 并发按 IP 计算，校园网 / 办公室 NAT 下几百人共用一个出口 IP 会被误伤，尤其是每台客户端启动都会请求的 `latest.json`。现在网关给第一次下载的浏览器发 `xl_dl` Cookie，按 Cookie 做滑动窗口配额（默认 10 分钟 20 次，`DOWNLOAD_QUOTA` / `DOWNLOAD_QUOTA_WINDOW` 可调），超出返回 429 与 `Retry-After`；`latest.json`、`Range` 续传、`HEAD` 不占配额，更新清单也不再按 IP 限流。nginx 的 IP 限流放宽到 120 次/分钟、burst 60、并发 50，只当宽松兜底；`xjtu-launcher.cn.conf` 与 `8.152.100.169_80.conf` 两处 vhost 及 `xjtu-launcher-limits.conf` 均已修改并 reload。验证：公网 IP 预览下同一 Cookie 前 20 次 302、第 21 次 429，响应带 `Set-Cookie` 与 `Retry-After`；`latest.json` 连续请求不受限；日志记 `download_quota_exceeded`，不记 Cookie 值。**这是公平性措施，不是防作弊**：换浏览器 / 清 Cookie 会重算，费用兜底仍靠 OSS 单链接限速、预算告警与访问日志；尚未在多人真实校园网下验证。

2026-11-08 点赞按钮的「我投过没有」改由服务端判定（按用户反馈“第一次进入页面竟然是红色的 1 人已支持，无法感知自己点了没有”）：根因是前端用 localStorage 记投票状态，服务端计数被重置后，只要总票数不为 0 就不会清掉本地的假「已支持」，而且标签把总票数和个人状态混在一起（「1 已支持」）。现在 `GET /stats` 按 `xl_voter` Cookie 返回逐方向的 `voted` 布尔值，页面以它为准，不再使用 localStorage；总票数始终显示「N 人支持」，自己投过时按钮变红并显示「N 人支持 · 你已投」，陌生人看到灰底「N 人支持」。验证：线上全新浏览器配置初始为灰底「2 人支持」，点击后变红「3 人支持 · 你已投」，`/stats` 的 `voted.design` 为 true，再点恢复「2 人支持」；取消后服务端回到 2/2/2，未影响用户已有的票。**尚未经过用户验收。**

2026-11-08 0.6.0 发布（按用户要求“同步到 main 后发版”）：版本号在 `package.json`、`package-lock.json` 两处、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json` 同步为 0.6.0，新建 [`docs/releases/v0.6.0.md`](../docs/releases/v0.6.0.md) 并登记索引，README 下载链接、`CONVENTIONS.md` 的当前版本一并更新；当时的版本分支合入 `dev` 后以 PR #1（`tested` 标签、三平台 `desktop` 通过）merge 进 `main`。首次自动发版失败：main 推送后 run `42431048625` 0 秒结束、没有任何 job。根因是 `release.yml` 的 `oss` job 在 **job 级 `env` 用 `${{ runner.temp }}`**，而 `runner` 上下文只对 step 可用，整份工作流在解析阶段被判无效；把 `OSS_CONFIG_FILE` 下沉到写配置与上传两个 step 后经 PR #2 合入，run `42431923416` 完整成功（prepare → verify → 三个平台串行构建并各做 10 秒启动冒烟 → `oss` → `publish`）。GitHub Release `v0.6.0` 已发布并标记 Latest，9 个资产齐全，Release 正文与版本记录逐字一致；`oss` job 首次真实执行：`v0.6.0/` 放 9 个资产、Bucket 根目录换成新 `latest.json`。复核：`http://8.152.100.169/latest.json` 返回 0.6.0 且六个平台地址指向 `http://8.152.100.169/download/v0.6.0/`；从网关重新下载三个安装包，字节数与 GitHub 资产一致（24745184 / 25638515 / 22246311），sha256 与已更新的 `website/downloads.json` 一致。**未完成 / 未验证**：官网 `downloads.json` 已改到 0.6.0 但站点尚未重新部署（`website/` 里还有其他窗口未提交的改动）；`latest.json` 的 `notes` 为空，应用内检查更新不显示说明；Windows 真机、平台构建包的安装启动、真实旧版升级链路均未验证。

2026-11-08 Windows 开源签名接入（按用户要求“先做 win 的开源 MIT 免费签名”）：选定 SignPath Foundation（公开仓库 + OSI 许可 + GitHub 托管 runner 构建，三项本项目都满足，免费）。工作流已接线但**尚未申请、未验证**：`release.yml` 的 Windows 任务在 `tauri-action` 之后上传未签名安装包、提交 SignPath 签名请求、下载签好的文件覆盖本地安装包，再用 `tauri signer sign` 重签更新包并调用 `tools/patch-latest-signature.mjs` 把 `latest.json` 两个 Windows 平台的 `signature` 换掉，最后 `gh release upload --clobber` 覆盖草稿资产；全部步骤以变量 `SIGNPATH_PROJECT_SLUG` 为开关，未设置时行为与 0.6.0 完全一致。新增 `.signpath/artifact-configuration.xml`（ZIP 里的 `*-setup.exe` 做 Authenticode）。只签外层安装包，NSIS 内部的应用 exe 不能被 SignPath 深入签名。申请与配置步骤写在 [SIGNING.md](operations/SIGNING.md)，需要的 Variables 是 `SIGNPATH_ORGANIZATION_ID` / `SIGNPATH_PROJECT_SLUG` / `SIGNPATH_SIGNING_POLICY_SLUG` / `SIGNPATH_ARTIFACT_CONFIGURATION_SLUG`，Secret 是 `SIGNPATH_API_TOKEN`。脚本已用线上 `latest.json` 本地验证，签名链路本身要等 SignPath 批准后才能真实跑一次。

2026-11-08 官网新增社区广场（按用户要求“在方向的左边加一个社区广场，进去之后就是类似软件图标的样式，三条杠竖着写更丰富、更便捷、更自由，XJTU 也要上去”）：首页与 Q&amp;A 导航在「方向」左侧新增「社区广场」，指向新页面 `website/community/`。视觉返工多次：用户先后否掉白底静态卡片、深色霓虹海报、纯直角首尾相接的深色块，最终明确“喜欢简洁、大方”，并安装了官方 `frontend-design` skill 辅助。定稿是白底、浅色、分离的三条胶囊式竖带：深紫 / 深青 / 深琥珀只作为文字色和极浅底色的提示，不再使用实心色块、渐变、阴影或发光；宋体竖排“更丰富 / 更便捷 / 更自由”作为标题，`h1` 只留给读屏；XJTU 是下方居中的黑色 Didot 斜体（Windows 回退 Bodoni MT / Georgia）。三条带之间有 20–56 px 留白，桌面单条约 327×600 px，窄屏约 110×490 px。动效：载入时逐条向上揭开、三条带不同相位上下浮动 8 px、悬停轻微放大并加深底色；`prefers-reduced-motion` 下全部关闭。第二屏是白底「建设中」卡片，说明之后对接应用内社区，不写尚未实现的功能。窄屏导航原先用 `.top nav a:nth-child(3)` 隐藏「方向」，加了新链接后会误伤「下载」，改为 `data-sm="hide"`。已部署到 `/srv/xjtu-launcher/site`，`/site/community/` 返回 200；1440 px 与 390 px 下 `body.scrollWidth` 均等于视口宽度。**页面内容与应用内社区组件尚未对接，最新视觉尚未经过用户验收。**

2026-11-08 插件中心改为内置插件（按用户要求“插件市场都是狗屎……现在就做我们内部的插件”）：删除远端市场、插件服务设置、本地导入、下载安装 / 卸载与 MCP 远端目录，`market.rs`、`src/market.ts`、`PluginSourceSettings.vue`、`tools/plugin-server/`、`examples/campus-links/`、`market_smoke` 示例一并移除。插件清单新增 `category`（campus / invention / lab）、`author`、`details`、`enabledByDefault`，`plugins/manifest.rs` 只接受已登记的内置 id，列表不再扫描目录。`AppConfig` 新增 `pluginLayout` 迁移标记，旧的 `pluginServer` / `checkPluginUpdates` / 桌宠字段只读不写，并把桌面宠物设置一次性搬到 `~/.xjtu-launcher/plugins/settings/cn.xjtu.desktop-pet.json`。新增 `plugins/settings.rs`（按插件校验、原子写入、64 KiB 上限、读写共用锁）与命令 `plugin_settings` / `save_plugin_settings`；桌面宠物改读插件设置，`pet-config-changed` 的整份 config 监听已删除。前端插件页改为「校园广场 / 拓展发明 / 创新小港 / 已安装插件」四分区，行式布局（名称、右侧简述、开关，单击展开作者 / 版本 / 详情），设置里的桌面宠物与插件服务分类删除；桌面宠物与字体美化成为两个默认关闭的插件页面，字体可按界面 / 标题 / 正文 / 课表数字 / 代码五区设置字体、字号、字重、行高与字距，关闭插件立即还原自带字体。可见文件区新增 `plugin/` 并参与存储迁移。验证：`cargo test` 161 项、Clippy 全目标、`vue-tsc --noEmit`、Vitest 82 项与 Prettier 通过；未构建验收包，插件中心、两个新页面与迁移后的真实旧配置均待用户真机验收，Windows 未验证。

2026-11-10 社区广场 v1 默认导航页（按用户确认的 v1 范围实现）：侧栏「社区」改名「社区广场」，`CommunityView.vue` 从占位空状态改为五个矩形板块卡（社团 / 课程攻略 / 校园生活 / 生涯分享 / 资源导航，3 + 2 布局），卡片右侧用两组抽象色块与板块图标交叉淡入淡出，悬停 / 键盘聚焦暂停，`prefers-reduced-motion` 下只保留一帧；中下部分新增全局搜索框与普通 / Agent 模式切换。普通搜索只匹配五个板块的名称、说明和关键词，无结果时明确显示「内容待开发」；点击板块只进入「该板块正在开发」占位，不出现示例条目。Agent 模式默认关闭：`AppConfig` 新增 `agentSearchEnabled`（默认 false），Agent 设置基础页新增「搜索服务 / 开启搜索服务 Agent」开关；后端新增 `features/community.rs` 的 `agent_search_status`（依次检查 Agent 设置插件启用、开关、默认模型与 Key，`probe=true` 时再以 5 秒超时探测模型列表）和 `community_agent_search`（只发送查询与固定系统提示，不挂工具、不写入 Agent 历史、不发送校园数据），`chat::complete_once` 支持 OpenAI 兼容 / Anthropic / Gemini 三种非流式协议。模型不可达或探测失败时 Agent 按钮置灰并显示「Agent 服务不可用」，Agent 回答固定标注「Agent 回答，未引用社区内容」。参考图 `docs/design/community-v1/reference-default.svg` 已补。验证：`vue-tsc --noEmit`、Vitest 99 项、Rust 181 项、Clippy 全目标与 `cargo fmt --check` 通过；**真实模型可达性与 Agent 回答未用真实 Key 验证，视觉与交互未获用户验收，Windows 未验证**。内容包、板块页、详情页、课程号搜索和 OSS 更新仍未实现。

2026-11-11 社区广场我的收藏与资源站点（按用户要求直接实现）：板块卡右上角新增星标，收藏后出现在页面顶部「我的收藏」；收藏项是 84×84 紧凑方块，只有图标和名称，悬停或键盘聚焦时横向展开到最多 280px，同一元素的图标与名称用 transform 平滑变为展开布局，描述延迟出现；整行 gap 从 26px 收到 8px，两侧方块一起向外让位，不横向滚动、不缩小其他方块。收藏顺序按加入顺序，只存本机 `localStorage`（`community.favorites:local`），读取时用 `parseFavoriteIds` 丢弃未知或重复 id。`links` 卡面名从「资源导航」改为「资源站点」，点进去是资源站点页：`SegmentedTabs` 提供「推荐」与目录分类，「推荐」显示 `featured` 站点；卡片含图标、标题、描述、标签、域名和复制地址，点主体经 `open_external` 用系统浏览器打开。数据不再硬编码：仓库根目录 `resources/community/sites.json` 与 `icons/` 通过 `bundle.resources` 打包，Rust 新增 `features/resources.rs` 的 `resource_sites` 命令读取、校验（版本、数量、URL、分类引用、图标路径与扩展名、体积上限）并把图标转成 data URL；`~/.xjtu-launcher/resources/community/` 存在 `sites.json` 时优先，图标缺失回退内置。首批登记 8 个能在现有代码中核实的学校服务地址，图标为自绘通用 SVG，未使用品牌素材。参考交互 `docs/design/community-v1/favorites-reference.html`。验证：`vue-tsc`、Vitest 103 项、Prettier、Rust 187 项、Clippy 与 `cargo fmt --check` 通过；**收藏动画、资源站点页和打包后的资源目录尚未真机验收**。

2026-11-10 0.6.6 发布（按用户要求“构建推送一下这版本，v0.6.6”后“直接发”）：版本号在 `package.json`、`package-lock.json` 两处、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json` 同步为 0.6.6，`prepare-release.mjs` 一致检查通过；新建 [`docs/releases/v0.6.6.md`](../docs/releases/v0.6.6.md) 并登记索引，README 三条下载链接、Q&A 页、`CONVENTIONS.md` 的当前版本一并更新。本地验证：前端 Vitest 99 项、Prettier、`vue-tsc` 与构建通过；Rust 181 项（14 项联网探测默认忽略）、Clippy `-D warnings`、`cargo fmt --check` 通过。提交 `dcf39a8` 推送到 `dev` 后 Desktop checks run `42821768420` 三平台通过；以 PR #3（`tested` 标签，仓库此前已有该标签）merge 进 `main`（`f130421`）。发版 run `42824173966` 完整成功：prepare → verify → macOS Apple 芯片 → macOS Intel → Windows（三个平台串行，两个 macOS 包各做 10 秒启动冒烟）→ `oss` → `publish`，2026-11-10 13:57 UTC 发布并标记 Latest，9 个资产齐全，Release 正文取 `v0.6.6.md`。Windows 的 SignPath 三个步骤因 `SIGNPATH_PROJECT_SLUG` 未配置而跳过，安装包仍未签名。复核：`http://8.152.100.169/latest.json` 返回 0.6.6，六个平台地址指向 `http://8.152.100.169/download/v0.6.6/`；从网关完整下载三个安装包，字节数为 25198029 / 26113584 / 22552892，sha256 与 GitHub 资产摘要一致，`website/downloads.json` 已更新到 0.6.6。`docs/promo/` 的宣传图未入库（含用户自备壁纸与真实作业会话，需确认授权）。**未完成 / 未验证**：官网尚未重新部署（`website/` 里还有用户未提交的改版）；`latest.json` 的 `notes` 仍为空；发布包没有在本机安装走一遍，Windows 真机与 0.6.0 → 0.6.6 升级链路未验证；社区板块真实内容、Agent 搜索真实 Key 回答、真实作业正式提交与自动归档均待验收。

2026-11-12 校园数据接口储备（按用户要求“先把这些接口全部实现了，分类实现，可以先不调用”）：把体育平台与移动交通大学公开前端中已核对的接口写成可复用适配器，不接命令、Agent 工具或界面。新增 `school/direct.rs` 收拢直连 CAS 客户端的 UA、Cookie、可信跳转与每服务会话读取；`school/sports/` 按业务分为 `fitness`（成绩、项目详情、视力、公告、预约、免测）、`run`（乐跑）、`course`（体育课成绩与作业）、`stadium`（场馆与订单）、`contest`（比赛），共享一个 `Session`，`index.php` 接口校验 `{status,data,info}`，v3 接口原样返回；`school/portal/` 按主机分为 `todo`（transaction）、`message`（message-service）、`me`（authx personal）、`service`（ywtb）、`reservation`、`bus`，统一走可信 URL + GET。`network.rs` 白名单新增 `superapp`、`transaction`、`message-service`、`reservation`、`xjbus`、`formflow`。原 `school/fitness.rs` 并入 `sports/fitness.rs`，`queries.rs` 的体测调用改用新会话。写接口（预约、免测、下单、报名、免跑）只拼装请求并注明预览 → 用户确认 → 执行，不自动调用。验证：`cargo fmt --check`、Clippy `-D warnings`、Rust 192 项测试通过（新增接口路径、返回格式、可信域名三组测试）；接口参数来自前端页面与脚本，**除体测学年列表外均未用真实账号验证**，乐跑与门户返回结构待实测。清单与边界见 [校园数据接口储备](reference/CAMPUS_DATA_SOURCES.md)。

2026-11-13 0.7.0 发布（按用户要求“构建推送发版”）：版本号在 `package.json`、`package-lock.json` 两处、`Cargo.toml`、`Cargo.lock`、`tauri.conf.json` 同步为 0.7.0，`prepare-release.mjs` 一致检查通过；新建 [`docs/releases/v0.7.0.md`](../docs/releases/v0.7.0.md) 并登记索引，README 三条下载链接、`docs/README.md`、`CONVENTIONS.md` 与 [dev.md](../dev.md) 的当前版本一并更新。本地验证：前端 Vitest 111 项、Prettier、`vue-tsc --noEmit` 与前端构建通过；Rust 203 项通过（13 项联网探测默认忽略）、Clippy `-D warnings` 与 `cargo fmt --check` 通过；本地发布配置构建出 `XJTU Launcher_0.7.0_aarch64.dmg`（24.41 MiB）。提交 `61b279c` 与 `b069ecd` 推送到 `dev` 后 Desktop checks run `43260951993` 三平台通过；首次 main-guard（run `43260951927`）因缺 `tested` 标签失败，按用户发版要求补标签后 run `43262454191` 通过，以 PR #6 merge 进 `main`。发版 run `43262612783` 完整成功：prepare → verify → macOS Apple 芯片 → macOS Intel → Windows（三个平台串行，每个 macOS 包各做 10 秒启动冒烟）→ `oss` → `publish`；Intel 与 Windows 在 GitHub 分配运行机的队列里各等了约 10 分钟，2026-11-12 17:31 UTC（本地 11-13 01:31）发布并标记 Latest，9 个资产齐全，Release 正文取 `v0.7.0.md`。Windows 的 SignPath 三个步骤因 `SIGNPATH_PROJECT_SLUG` 未配置而跳过，安装包仍未签名。复核：`http://8.152.100.169/latest.json` 返回 0.7.0，六个平台地址指向 `http://8.152.100.169/download/v0.7.0/`；官网 `http://8.152.100.169/site/downloads.json` 已由 `oss` 作业重建为 0.7.0；从网关完整下载三个安装包，字节数为 25345355 / 26266112 / 22641155，sha256 与 GitHub 资产摘要一致，`website/downloads.json` 静态副本已同步到 0.7.0（`date` 取清单的 UTC 日期 2026-11-12）。**未完成 / 未验证**：`latest.json` 的 `notes` 仍为空；官网 `website/` 的改版尚未重新部署；发布包没有在本机安装走一遍，Windows 真机与升级链路未验证；体测 `checkLogin`、场馆开放时段清单、场馆 / 图书馆的 WebVPN 路径、个人画像口径、校园 v2 视觉验收与反馈页均待真实账号或用户验收。

2026-11-14 研究生支持第一期（按用户“做一下研究生支持吧”）：新增 `school/graduate.rs`，研究生账号的成绩与学期改由研究生管理信息系统（GMIS）读取，不再落到只支持本科的 jwxt 客户端。登录复用账号保存的 CAS Cookie：先试 `https://gmis.xjtu.edu.cn/pyxx/pygl/xscjcx/index`，未登录时走 `org.xjtu.edu.cn` 的 OAuth 入口（appId 1036）。该入口登记的 `redirectUri` 是明文 HTTP，`network::gmis_callback` 只接受 `http://gmis.xjtu.edu.cn/pyxx/sso/login` 上的合法 `code` 并改写为 HTTPS 交换，从不请求或解析明文页面；`gmis.xjtu.edu.cn` 加入可信域名。成绩页一次读取后同时供成绩与学期使用：按 `table#sample-table-1` 的三块顺序识别学位课程 / 选修课程 / 必修环节，7 列取名称、学分、选修学期、成绩，5 列的必修环节没有学期；没有成绩的行跳过，绩点按 XJTU 分数段换算（与参考工具箱 `gmis/score.py` 的规则表一致），文本成绩的绩点留空。`Query::Grades` 带学期时在本地按行显示的学期过滤，`Query::Terms` 只返回已有成绩的学期（新的在前，名称由代码推出），不补空学期。考试、评教、空闲教室、全校课程在研究生账号下返回明确原因（GMIS 不提供考试；评教在 GSTE，尚未接入；空教室与全校课程由本科教务提供），不再出现“教务登录态已失效”这类误导错误。前端成绩与考试页的“教务系统”按钮按账号身份打开 GMIS 或本科教务（`academicSystemUrl`）。课表与考勤继续复用 `yjs-kq`，未改协议。验证：`cargo fmt`、Clippy `-D warnings`、Rust 208 项（14 项联网探测默认忽略）、`vue-tsc --noEmit`、Vitest 111 项、Prettier 通过；新增 HTML 解析、学期标签归一化、无表格报错与 HTTP 回调改写测试。**未验证**：没有真实研究生账号，GMIS 的 OAuth 能否凭已保存的 CAS Cookie 免密通过、成绩页第 3 列是否确为学期、真实页面结构与绩点口径、`yjs-kq` 课表/考勤、WebVPN 路径都待实测；Windows 未验证。

2026-11-13 字体下载源加备用镜像（按用户“开始 v0.7.1，首先字体换源，现在是 github 源，可以做默认，但是国内无法访问，要有备用源”与“用联网搜索找点镜像吧，自己做太费钱了”）：`features/fonts.rs` 的目录从单一 `url` / `size` / `sha256` 改为按顺序尝试的 `sources` 列表，每项自带尺寸与 SHA-256，下载失败、应答不是预期字节或哈希不符都换下一个源，全部失败才报“N 个下载源都未成功”，中止信号在源之间也检查。源分三类：直链文件、7z、npm 的 `.tgz`；新增 `flate2` 与 `tar` 在应用内解出 `package/...` 成员，解压后再校验内层文件的大小与哈希，与原 7z 路径一致。按用户 2026-11-14「把 npm 阿里云当作最主要的，GitHub 做兜底」的要求，npmmirror（阿里云 npm 镜像）排在每个字体的第一源，GitHub 降为最后兜底；源都先做了实测再登记（2026-11-13 全部联网复核）：思源宋体用 npmmirror `@betteroffice/fonts-cjk@0.4.2`，再退到 jsDelivr 固定提交（与 GitHub 逐字节相同）与 GitHub；霞鹜文楷、霞鹜新晰黑、更纱黑体用 npmmirror `@fontpkg/*` 的 tarball，最后退到 GitHub。目录页显示的大小取字体文件本身（压缩包内层），不取 tarball 体积。公共 GitHub 反向代理实测不可用（ghproxy.cn 已成待售域名、gh-proxy.net / gitproxy.click 返回 JS 挑战页、ghproxy.net 约 9 KB/s），未采用；中科大 / 清华 / 南大镜像的 GitHub release 目录不收这些字体，Gitee 与 GitCode 对大文件要登录或限流。镜像版本落后于官方（文楷 1.520.0 对 1.530、新晰黑 1.110.0 对 1.308、更纱 0.36.0 对 1.0.43），均为完整 CJK Regular，字体族名不变，代码注释与本节都写明这是旧版本而不是同一个文件。测试：目录完整性测试扩展到每个源（HTTPS、尺寸、哈希、GitHub 排第一、至少一个备用源、压缩包内层校验），新增 `tgz` 解包单元测试与联网测试 `live_catalog_sources_match_their_pinned_hashes`（默认忽略，一次下载约 300 MB）。本地验证：Rust 204 项通过（14 项联网探测默认忽略），联网测试把 9 个源全部下载并逐项核对尺寸、SHA-256 与解压后内层文件，全部通过；Clippy `-D warnings` 与 `cargo fmt --check` 通过。**未验证**：没有在真机验收包里用被墙的网络实际走一遍“GitHub 失败 → 自动换镜像”，前端没有改动因此也没有新增界面验收点；Windows 未验证。

2026-11-14 社区广场内容包管线（按用户“我们现在要专注于做社区”）：先把不涉及新视觉的底层补齐，板块页与详情页仍只有「待开发」占位。仓库新增 `community/` 源目录：`sections.json` 是内容包头（`schemaVersion` / `revision` / `contentVersion` / `updatedAt`）与五个固定板块；每条内容是 `items/<板块>/<slug>.json` 元数据加同名的 `.md` 正文，图片放 `assets/<板块>/<slug>/`。新增 `scripts/build-community.mjs` 校验字段、长度、日期、URL、课程号、授权方式、正文里的 HTML / `javascript:` / 远程图片，把封面与正文相对图片内嵌成 data URI，执行「非图片内容全包 ≤10 MB、单条 ≤2 MB」与单图 300 KiB 软提示，生成 `community/pack.json`；`--check` 只校验，`npm run build` 已接入，坏内容会让构建失败。新增 `src-tauri/src/features/community_pack.rs` 作为运行期信任边界：不只信构建脚本，重新执行同一套校验后才把内容交给界面；`community_pack` 命令优先读 `~/.xjtu-launcher/resources/community/pack.json`，无效时回退内置包并在 `warning` 说明原因。**当前 `pack.json` 有 0 条内容**，五个板块只有元数据——按约定，首批社团 / 课程 / 生活 / 生涯内容必须由用户提供来源与授权后写入，不生成示例条目。前端未改，因此没有新增界面；命令尚未接入页面。验证：Rust 218 项通过（14 项联网探测默认忽略，新增 10 项内容包校验测试）、Clippy `-D warnings`、`cargo fmt --check`、Vitest 111 项、`npm run build`（含内容包一致性检查）与 Prettier 通过；构建脚本另用临时目录跑了有效条目、图片内嵌与 5 类错误条目的冒烟测试。**未验证 / 未做**：板块页、详情页与内容搜索仍需先出参考图并由用户确认后实现；下载包写入、OSS 更新与签名仍等 HTTPS；真实内容尚未提供。

## 字体

Windows 默认的微软雅黑在界面字号下偏粗，因此把 Noto Sans SC（SIL OFL 1.1）子集化后内嵌进应用：`src/assets/fonts/noto-sans-sc.woff2`（约 5.7 MB，覆盖常用拉丁、标点和 U+4E00–U+9FFF 汉字，可变字重 100–900）。样式表用 `@font-face` 注册为 `XJTU Sans SC`，仅在 `.platform-windows` 下排在字体栈首位；macOS 继续使用系统 SF Pro + 苹方。许可证文本 `src/assets/fonts/OFL.txt` 通过 `bundle.resources` 随应用分发。重新生成子集可用 `python3 -m fontTools.subset`，参数见提交记录。

## 下一步

完整清单、依赖与验收条件见 [需求时间线](planning/need-do.md)。近期的优先顺序：

1. 由用户验收插件中心、字体美化与桌面宠物页，以及工作台的「提交后自动归档」开关与一次真实提交后的归档结果；部署应用更新源时按 [发布指南](operations/RELEASING.md) 配置，并优先关闭 [P0：更新镜像临时使用 HTTP](operations/P0.md)。
2. 调整并确认校园查询 / 评教页面，接入已存在的 Rust 服务，逐项做真实账号验收。
3. 在校园网下用真实账号联调学籍档案、图书馆座位和场馆页面，随后按用户反馈调整。
4. 由用户选择一个真实作业验收 `campus_lms_submit` 的预览、上传与正式提交，并验收评教的预览与（在用户明确要求下的）正式提交；在验收前不要把 `confirm=true` 用于真实作业或真实评教。随后再迁入讨论 / 问卷、图书馆与场馆预订等写能力。Agent、MCP、Skills 与记忆已实现，仍需真实模型验证与用户验收；前端仍先出参考图并获准。

2026-11-09 思源学堂会话续登与 MCP 作业上传修复（按用户反馈“MCP 上传作业的工具没法用，计算机网络的第二次作业没办法上传”，并授权用同一份答案重传复现，允许重复提交）：两个根因。一是 CAS 自动刷新 `refresh_saved_session` 用 `Book::upsert` 整体替换账号，把 `sites`（思源学堂 / 学籍 / 场馆会话）、`direct_cookies` 与保存的密码一起清空，刷新后 `campus_lms_submit` 直接报“请先完成思源学堂登录”。二是思源学堂对过期会话返回 **HTTP 200** 加 `{"success":false,"url":"/login","message":"您的会话已经过期"}`，旧 `send()` 只看状态码，把过期载荷当正常 JSON 继续解析，最终报成“课程列表格式已变化”，也不会触发续登。修复：写回账号时保留已有的 `sites`、`direct_cookies` 与加密密码；抽出 `renew_lms_session`，设置页按钮与 MCP 路径共用；`lms.rs` 新增 `LOGIN_EXPIRED` / `LOGIN_REQUIRED` 与 `login_expired()`，`send()` 遇到 200 过期载荷直接报登录失效；`run_lms_homework_checked` 遇到登录失效时续登一次、校验账号代次未变后重试，续登发生在任何文件上传之前，已到达学校的提交不重试，要求验证码 / MFA 时提示手动登录。`homework_submit` 结果补上 `courseId`，供归档定位课程。验证：真实账号经本机 MCP 先 `confirm=false` 预览、再 `confirm=true` 提交计算机网络原理「第二章作业」（activity `1632977`），返回 `submissionId: 2101649`，时间 23:56:29（截止 23:59）；学校把同名文件存成 `第二章作业答案(1).md`，记录中两次提交都在。Rust 163 项（含过期载荷与 CAS 刷新回归测试）、前端 84 项、Clippy、`vue-tsc`、Prettier 通过；本次修改尚未提交。

2026-11-09 工作台 MCP 完整读写与提交后自动归档（按用户对“工作台存储文件的地方需不需要透出 API、上传作业是否自动同步到工作台文件夹”的回答：开放程度选“完整读写”，同步方式选“复制并绑定，默认开启”）：新增 `workbench_files`（`overview` 学期与课程、`folder` 列文件、`search` 按名称 / 作业 / 标签 / 备注 / 文件夹匹配，最多 100 条）与 `workbench_edit`（`mkdir` / `import` / `update` / `delete`），在个人页 MCP 中列入“工作台”分区，`workbench_edit` 标记为写 / 改 / 删。所有编辑默认只返回 `confirmRequired: true` 与中文说明，带 `confirm=true` 才执行；路径先做隐藏目录与 `..` 拒绝、再经 `relative_inside` 规范化，必须落在当前账号的工作区根目录内。底层 `workbench/mod.rs` 新增 `preview_import`（只校验不复制）、`file` / `file_node` / `bind_assignment`（绑定作业时保留用户标签与备注）、`archive_files` / `archive_one` 与 `search`；归档先按文件大小与 SHA-256（64 KB 分块）在目标课程文件夹里查重，同内容直接复用，文件本来就在带课程标记的文件夹里则原地绑定、不再复制。正式提交成功后（`confirm=true` 且非草稿）`archive_homework` 读取 `workbenchAutoArchive`（默认开），按同步状态里的课程编号找课程文件夹，找不到再一次查询课程列表，课程有非空学期标签才建文件夹；没有文件、设置关闭或归档失败都不改变提交结果，失败只作为 `warnings` 返回。`AppConfig` 新增 `workbenchAutoArchive`，“应用设置 → 存储 → 文件位置”加开关（默认开）。验证：Rust 168 项（新增预览、去重归档、原地绑定、搜索与配置往返测试）、前端 84 项、Clippy、`vue-tsc`、Prettier 通过。验收包 `~/.xjtu-launcher-accept` 用真实账号经 MCP 实测：`overview` 同步出学期与课程（含编号 33614「计算机网络原理」），`import` 预览返回文件信息与 `confirmRequired`，确认导入后 `update` 绑定“第二章作业 / activityId 1632977 / 标签 / 备注”，`search` 能命中，确认 `delete` 后文件夹回到 0 个文件，`../etc/passwd` 被拒绝——测试文件与索引已还原。**未验证**：作业已于 2026-11-08 23:59 截止，没有执行真实正式提交，提交成功后的自动复制 / 绑定链路只有单元测试覆盖；设置开关与归档结果提示待用户真机验收；Windows 未验证。

2026-11-10 字体库（按用户“在字体设置里提供字体加载 / 替换，点击提供的字体，显示预览和下载链接，下载后自动装上”的要求；用户随后明确“别名加入代办、界面字体具体设置也加入代办，先实现字体功能，字体一行太大，要和上面的设置协调”）：新增 `src-tauri/src/features/fonts.rs` 与六个命令 `fonts_state` / `font_download` / `font_download_cancel` / `font_add_local` / `font_remove` / `font_data`。固定四个官方来源：霞鹜文楷、霞鹜新晰黑、思源宋体（Noto Serif SC）、更纱黑体；每条带尺寸与 SHA-256，命令只接受目录 id，不接受调用方 URL。下载用 reqwest 流式写入 `~/.xjtu-launcher/resources/fonts/` 的临时文件，按 150 ms 节流发 `font-download` 事件，校验下载大小与 SHA-256；更纱黑体下载官方 `SarasaGothicSC-TTF-1.0.43.7z`（约 60 MB）后用 `sevenz-rust2` 在应用内解压出 `SarasaGothicSC-Regular.ttf`（23 MB），再校验解压后哈希并原子写入。索引 `index.json` 记录字体 id、family、文件、大小、哈希与添加时间；`fonts_state` 会清掉指向缺失文件的条目。本地添加支持 `.ttf` / `.otf` / `.woff` / `.woff2`，上限 100 MB；TTF/OTF 用 `ttf-parser` 读取 family（优先排版族名与中文字名），WOFF 回退文件名；同 SHA-256 复用已有条目，重名 family 追加序号。前端 `fonts.ts` 用 `fetch` 风格的原生 IPC 字节创建 `FontFace`，只在应用内加载，不写系统字体目录；`applyFonts` 改为异步，先装载设置中引用到的字体再写 CSS 变量，并用代次号避免旧的异步结果覆盖新设置。`FontBeautifyView.vue` 新增紧凑「字体库」分组：每行沿用 `SettingRow` 的行高、分隔线与 `.btn small` 按钮，左侧 96×37 预览图，行内显示真实下载进度（解压时用不确定进度）；「应用」一次写入五个区域但保留字号、字重、行高、字距；已应用后按钮改为「取消应用」，只把引用该字体的区域恢复系统字体、保留下载文件；删除收进行尾「⋯」菜单并弹确认框，确认后才删文件。下载与应用按钮改为白底、强调色描边并带下载图标，不再用半透明色块；本地添加在分组标题右侧。用户进一步要求字体区域不要弹窗并重做分类：五个存储区域在页面上归并为「全局 / 标题 / 正文 / 代码」四类，课表跟随全局（`normalizeFontSettings` 把 `timetable.family` 同步到 `ui.family`，但保留课表自己的字号 / 字重默认值）；点击类别行在下方就地展开，字体用 `MenuSelect`，字号、字重、行高、字距各占一行并使用自绘滑杆（强调色填充轨道、白色圆形滑块）；展开区顶部标明预览类别与作用范围，样例和页面本身随拖动实时变化，切换类别时手风琴式收起上一项。字体库行尾的来源 / 应用 / 取消应用 / 更多按钮统一固定宽度与 26 px 高度，保证跨行对齐。每个存储区域新增可选的 `color`（空字符串表示跟随主题，否则必须是 `#rrggbb`）：`plugins/settings.rs` 校验并回退，`applyFonts` 只在有颜色时给根元素加 `font-color-<region>` 类并写 `--plugin-<region>-color`，`fonts.css` 按区域选择器应用；全局颜色同时覆盖课表。编辑区新增「颜色」行，用系统色块选择器，选色实时预览，点「清除」恢复跟随主题。字体别名、字体选择弹窗改版按用户要求移入 [need-do](planning/need-do.md) 的未排期项，设计稿移到 `docs/design/font-library-v1/backlog/`。`plugins/settings.rs` 的 family 校验改为 Unicode 字母数字 + 空格 / `-` / `_` / `.`，上限 64，与导入时的清洗规则一致。验证：Rust 173 项（新增字体目录完整性、文件名越界、family 清洗、重名后缀与 SHA-256 测试）、前端 92 项（新增字体栈、全局应用、分类覆盖与 normalize 测试）、Clippy `-D warnings`、`vue-tsc`、Prettier 通过；验收包 `~/.xjtu-launcher-accept` 已构建并启动。**未验证**：四个字体的真实下载、进度 / 取消、更纱 7z 解压、在 macOS 与 Windows 的真实字体渲染、本地字体添加、重启后恢复与取消应用 / 删除的区分均待用户真机验收；未提交。

2026-11-12 思源学堂「仅预览」资料可保存（按用户“人工智能这门课很多 PPT 不允许下载，但能 view，既然能 view 就能拿下来，先定位再尝试拿下来”）：定位结论是 `allow_download` 只是学校网页前端的显示开关，服务端没有据此拦截。用真实账号探测「人工智能」（课程 `33665`）的 7 个附件：`/api/uploads/{id}/blob` 对 5 个 `allow_download=false` 的 PDF 仍返回 302 到 `media.xjtu.edu.cn/download/file/<hash>`，跟随该地址得到 `200 application/pdf`，字节数与学校登记的 `size` 完全一致，文件头为 `%PDF-1.7`；PDF 的预览接口返回的也是同一个文件地址，Office 文档的预览才会转成 `processed/*.pdf`。现有后端 `Client::file_url` / `save_file` 本来就不检查该标记，用真实账号把「第一章 绪论.pdf」保存到临时文件得到 2,788,559 字节、PDF 文件头正确，随后删除临时文件。前端原先在三处用 `allowDownload` 隐藏下载按钮：课程资料总表的行改为始终提供「下载」，思源学堂活动附件、作业提交记录与评阅附件的 `FileRow` 移除 `:downloadable="file.allowDownload"`，仍保留「打开」。只有实际保存动作由用户点击触发，没有批量或自动下载；签名地址与 Cookie 不进入日志或界面。验证：前端 103 项 Vitest、`vue-tsc` 构建、Prettier、Rust 187 项（16 项联网探测忽略）、Clippy `-D warnings` 与 `cargo fmt --check` 通过；真实账号验证的是后端保存路径，界面按钮与 12 MB 大文件仍待用户真机验收，Windows 未验证。同日另用真实账号找到一条历史作业提交（活动 `1454645`「OS第一次作业」，提交 `1831844`，附件 `7599464`「1.md」，2,272 字节），提交记录的 `uploads` 与课程资料走同一个 `upload()` 映射，`save_file` 成功保存并删除临时文件；因此作业提交附件、评阅附件也能用同一套「下载」按钮保存。

2026-11-15 移除作业提交的本地截止拦截（按用户“我们不要在 app 里面再做一层可能有意外的拦截”）：真实账号上暴露了误判——计算机组成与结构专题实验「实验一」（活动 `1542926`）老师放开了补交，网页上能看到补交入口并成功提交（提交 `2191376`，2026-11-15 13:04:02，748,253 字节），但 `GET /api/activities/1542926` 在提交成功后仍返回 `is_closed: true`、`is_resubmit_open: false`、`user_submit_count: 0`，`campus_lms_submit` 因此在上传前直接拒绝。修复：删除 `lms.rs` 的 `submission_blocked()` 与 `homework_submit` 的上传前拦截，能否提交完全由思源学堂裁决——服务端 4xx 时仍按原逻辑清理本次上传并返回学校给出的原因；`homework_preview` 的 `canSubmit` 恒为 true，`closed` / `resubmitOpen` 只作展示。工作台提交弹窗不再因 `canSubmit` 禁用「确认提交」，状态行改为「已截止 · 仍可尝试提交」；`campus_lms_submit` 的工具说明同步改为“以思源学堂的答复为准，不做本地截止判断”。同时逐个复核其余 MCP 写工具：评教的拦截只基于本地预览令牌与输入校验（15 分钟 TTL、账号 / 会话代次），场馆、课表、工作台、下载都没有按远端状态预判合法性，未发现同类拦截。验证：Rust 217 项（删除 `closed_homework_refuses_before_uploading`）、`cargo fmt --check`、`vue-tsc --noEmit`、Vitest 111 项、Prettier 通过。**未验证**：没有用真实账号复跑一次“已截止作业被学校接受”的提交（实验一已在网页提交），弹窗文案与按钮改动待用户真机验收；未重新构建安装包。

2026-11-23 桌面宠物全线关闭收尾（按待办清单「桌宠插件全线关闭」：桌宠卡顿和 bug 太多，修复并验证前不恢复默认启用）：新装配置早已是 `enabledByDefault: false`，但 `pluginLayout` 1 的旧配置会保留正在使用的桌宠。新增 revision 2 迁移：`migrate_plugin_layout` 对 revision < 2 的配置无条件把 `cn.xjtu.desktop-pet` 加入 `disabledPlugins`，并把标记写到 2；已经手动重新打开的配置（`pluginLayout` 2 且不在禁用列表）再次加载不会被覆盖，避免每次启动都把用户的开关改回去。前端 `defaultConfig` 的 `pluginLayout` 同步为 2，`AppConfig::validate` 的迁移上限改为 2。关闭状态下：侧栏与插件页面沿 `disabledPlugins` 过滤；`initialize` 不创建隐藏的宠物窗口；校园通知轮询改为 `start_polling` 惰性启动，只有初始化或 `sync_config` 时桌宠为启用才创建任务，关闭启动的进程完全不建轮询；`pet_preview` 在插件关闭时直接拒绝，防止陈旧调用把窗口叫回来。测试：更新两条迁移用例，新增「revision 2 不会撤销之后的手动启用」。验证：Rust 224 项通过（14 项联网探测默认忽略）、Clippy `-D warnings`、`cargo fmt --check`、Vitest 124 项、Prettier 与前端构建通过。**未验证**：没有构建真机验收包，旧配置升级后的迁移、关闭状态下无窗口 / 无轮询、重新打开后重启仍保持，均待用户真机确认；Windows 未验证。

2026-11-23 反馈页 P0.5 收尾（按待办清单「反馈页 P0.5 收尾」）：Q&A 页底部操作区在下载按钮与 GitHub 提问之间新增「反馈与建议」，指向 `../../feedback/`；同一段回答改为先引导反馈页提交版本号、系统与复现步骤，再给 GitHub Issue 作为备选。首页、preview、社区、Q&A、致谢五个页脚在 GitHub 后补「反馈」链接，反馈页自身不重复；preview 页依赖 `<base href="../">`，链接仍按站点根解析。验证：本地脚本检查 `website/` 六个页面的相对链接无断链（preview 的 base 已计入），未新增样式或脚本。**未部署**：线上 `/feedback/` 返回 200，但新按钮与页脚改动要重新上传 `website/` 后才可见；部署与线上链接检查待下一次网站发布。

2026-12-05 0.8.2 发布（按用户“把思源网盘也默认打开，像我现在这样；把新加的功能都 MCP 透出；之后直接推过去，发版本 0.8.2”）：思源网盘改为默认开启，`pluginLayout` 4 迁移会移除此前自动写入的禁用标记，用户仍可在插件中心或插件页关闭。MCP 新增 `campus_lms_drive`（列表 / 容量 / 限额 / 关联处 / WebDAV 状态）、`campus_lms_drive_download`（分片自动合并）与 `campus_lms_drive_edit`（上传 / 新建 / 重命名 / 删除，默认预览、`confirm=true` 执行），内置工具从 17 个增至 20 个（15 只读 + 5 写）；`tool_names`、MCP 页面分类与 README 计数同步。首次推送后 CI 三平台全部失败，原因是 `src-tauri/Cargo.toml` 的 `xjtu-login-core` 只指向本机同级目录，GitHub Actions 上没有该路径；把这份 MIT 内核源码收进 `vendor/xjtu-login-core` 并改为仓库内路径依赖，补充 `VENDORED.md` 说明更新方式，之后 CI 通过。发布流程：PR #11（`tested` 标签）合并到 `main`（`f317ca3`），发布工作流 `47499704045` 成功，GitHub Release `v0.8.2` 九个资产齐全；线上 `latest.json` 返回 0.8.2、`notes` 为版本记录正文、六个平台地址指向 `https://xjtu-launcher.cn/download/v0.8.2/`，`website/downloads.json` 已同步三个安装包的实际大小与 SHA-256。验证：前端 Vitest 185 项、Rust 352 项、Clippy `-D warnings`、`cargo fmt --check`、`vue-tsc` 与前端构建通过；macOS 构建包由用户自测确认。**未验证**：Windows 实机安装、2 GB 分片下载、Finder Range / 锁 / 断线重连、MCP 三个网盘工具的真实账号逐项调用。

2026-11-23 更新源切回 HTTPS（按用户「ssl好了」）：域名 `xjtu-launcher.cn` 与 `www` 已解析，Let's Encrypt ECC 证书（2026-11-23 → 2027-02-21）上线，443 正常、80 强制跳转；外网核对 `https://xjtu-launcher.cn/`、`/api/stats`、`/feedback/`、`/community/`、`/thanks/`、`/doc/qa/` 均为 200，`/latest.json` 302 到私有 OSS，`/download/v0.7.0/XJTU.Launcher_0.7.0_x64.dmg` 跟随跳转后 200。代码按 [P0.md](operations/P0.md) 的退出条件切换：`features/updates.rs` 的 `DEFAULT_ENDPOINT`、`release.yml` 的 `XJTU_UPDATE_ENDPOINT` 改为 `https://xjtu-launcher.cn/latest.json`；`core/config.rs` 的 `bad_update_endpoint` 只接受 HTTPS，并在 `load` 时清空旧配置里保存的 HTTP 自建镜像、回退到内置地址，避免升级后整份配置校验失败；`AppUpdateSettings.vue` 同步只接受 HTTPS；`tools/prepare-release.mjs` 要求 HTTPS，且不再写入 `dangerousInsecureTransportProtocol`。GitHub 仓库变量 `OSS_PUBLIC_BASE` 与 `XJTU_UPDATE_ENDPOINT` 已同步改为 HTTPS，下一版 `oss` 作业会把清单里六个平台地址改写成域名。0.5.x 的 `/xjtu-launcher/latest.json` 与 0.6.0–0.7.0 的 `http://8.152.100.169/latest.json` 继续由 nginx 转发，IP 站点与 80 端口保留到旧版装机量可忽略。验证：Rust 配置测试 18 项（新增 HTTP 镜像回退与 HTTPS-only 用例）、Clippy `-D warnings`、`cargo fmt --check` 待整批跑；`node tools/prepare-release.mjs` 对 HTTP 端点报错退出、对 HTTPS 端点生成不含 `dangerousInsecureTransportProtocol` 的发布配置。**未完成 / 未验证**：当前线上 `latest.json` 的六个平台下载地址仍指向 `http://8.152.100.169/download/...`，要在下一次 `oss` 作业或手动重写清单后才会变成 HTTPS 域名；没有用 0.7.0 客户端走一遍 HTTPS 检查更新，也没有用新安装包验证下载、签名与安装重启。证书续期定时任务尚未安装（见 [WEBSITE.md](operations/WEBSITE.md)）。
