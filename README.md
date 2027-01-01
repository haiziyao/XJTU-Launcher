# XJTU Launcher

[![最新版本](https://img.shields.io/github/v/release/haiziyao/XJTU-Launcher?label=%E4%B8%8B%E8%BD%BD&style=flat-square)](https://github.com/haiziyao/XJTU-Launcher/releases/latest)
[![MIT](https://img.shields.io/badge/Launcher-MIT-blue?style=flat-square)](LICENSE)
[![Login Core](https://img.shields.io/badge/Login_Core-MITNC--1.0-b31b1b?style=flat-square)](resources/licenses/xjtu-login-core-LICENSE)

**把交大人的校园生活，收进一个桌面应用。**

交大 Launcher 面向西安交通大学学生，支持 macOS 和 Windows。从早上查第一节课在哪栋楼，到课后找回放、整理讲义、交作业，课表、思源学堂和本地课程文件都能在同一个窗口里打开。

[下载安装](#下载安装) · [功能一览](#主要功能) · [架构与依赖](#架构与依赖) · [使用指南](docs/guide.md) · [版本记录](docs/releases/README.md)

![交大 Launcher 的桌面主页](website/assets/direction-home-v09.webp)

## 主要功能

[主页](#经典主页与灵动白板) · [课表](#校园账号与课表) · [教务](#教务与校园生活) · [思源学堂](#思源学堂与课程回放) · [工作台](#课程工作台) · [网盘](#思源网盘与-webdav) · [社区](#社区广场) · [Agent](#校园-agent) · [MCP](#本机-mcp-接口) · [插件](#内置插件与桌面设置)

### 经典主页与灵动白板

经典主页默认把今天的课、常用校园入口和教务通知放在一起。想让临近截止的作业更显眼，可以切到灵动白板，把待办拖到课表旁边，再放上一张月历。

- **经典主页**可以调整分区顺序，把通知区换成常用插件，也可以收起侧栏，给课程和通知留出更多空间。
- **灵动白板**支持自由摆放卡片。切回经典主页后，白板的布局和配色会保留。
- **小窗口**会把超出边界的白板卡片临时移回可见区域，拉宽窗口后再按保存的位置显示。

| 经典主页 | 自定义壁纸与字体 |
| --- | --- |
| ![经典主页的课程、快捷入口和教务通知](website/assets/home-clean.jpg) | ![使用壁纸和霞鹜文楷的主页](website/assets/home-style.jpg) |

### 校园账号与课表

- **校园登录**支持账号密码、短信验证码和扫码。可保存多个账号，课表、成绩等缓存按账号隔离。
- **按周看课**。课程块标出上课时间、教室和教师。切换周次时，可以对照单双周安排和临时调课。
- **本地调整**。实验课换了教室，直接修改地点和上课周次。也可以为自习、组会添加课程，或隐藏不再上的课。本地改动随时可以恢复为学校课表。
- **校园网站**。需要回到原站时，可以在独立窗口打开一网通办、教务系统、思源学堂和图书馆，复用当前账号的登录状态。

![按周查看课程时间、地点与授课教师](website/assets/timetable.jpg)

### 教务与校园生活

| 想做什么 | 在 Launcher 里可以查到什么 |
| --- | --- |
| 准备选课 | 按学期和课程名检索全校课程，对照校历查看开学、教学周和假期安排。 |
| 安排复习 | 查看考试时间、地点和考场，按日期与节次寻找空闲教室。 |
| 核对学业记录 | 分学期查成绩和绩点，查看学籍、体测、考勤与刷卡记录。评教支持逐门预览后提交。 |
| 找自习座位或运动场地 | 按楼层和阅览区查看图书馆空座，查询场馆开放时段和个人预订。 |
| 查校园卡 | 查看余额和近 30 天的消费流水。 |
| 读校园通知 | 按栏目筛选教务处、学校主页、研究生院等来源，在列表旁阅读正文、表格和附件。 |

![在畅行校园中筛选通知并阅读正文和附件](website/assets/campus-notice.jpg)

### 思源学堂与课程回放

打开「畅行校园」的待办，就能看到这周和以后要交的作业。选中一项，右侧会列出课程、提交要求和截止时间。需要在原网页完成时，可直接跳到对应的思源学堂页面。

![按截止时间分组的待办与选中作业的详细要求](website/assets/campus-tools.jpg)

- **课程资料**按学期和课程归类，可以查看学习资料、在线视频、讨论、活动附件和作业记录。
- **课程回放**可以从课时详情进入。启用「回放截取」后，可从录播中提取幻灯片、去掉重复画面，再整理成 PDF 或图片压缩包。
- **作业反馈**可以查看提交记录、分数和教师批语，方便对照上次交的版本继续修改。

### 课程工作台

工作台把一门课的作业和本地文件放在一起。按学期展开文件夹，选中课程后就能看到这门课的待办和已有资料。

![工作台的学期目录、课程列表与未交作业统计](website/assets/workbench.jpg)

1. **整理资料**。讲义、代码和实验报告保存在普通文件夹中，可以直接用访达或文件资源管理器打开。课程按编号关联，改文件夹名后仍能识别。
2. **预览提交**。选择作业，添加本地文件或填写文字，核对课程、作业名、附件和正文后再确认。
3. **保留副本**。开启自动归档后，提交成功才会把附件复制到课程文件夹。原件留在原处，归档失败也会单独提示。

### 思源网盘与 WebDAV

工作台管理本地文件，思源网盘连接思源学堂的个人资源库。可以查看容量和文件关联位置，上传、下载、重命名文件，或按课程建立文件夹。

- 大文件上传时可自动分片，下载时合并还原。
- 在 macOS 上可以通过 WebDAV 将网盘挂载到访达，和本地课程文件并排整理。

![思源网盘的 WebDAV 挂载设置](website/assets/direction-webdav.webp)

### 社区广场

常用的教务系统、图书馆和一卡通入口集中在资源站点。可以按分类浏览，也可以把常看的板块加星，固定到「我的收藏」。

![社区广场的收藏区、帖子中心和资源站点入口](website/assets/community.jpg)

登录社区账号后，帖子中心可以浏览标题、短摘要和 AI 摘要。点开条目会在系统浏览器中打开原帖，正文、回复和附件留在原站。校园账号和社区账号分别管理。

### 校园 Agent

配置模型后，可以直接问「周五下午哪几节没课？」「这周还没交的作业里，哪一份最早截止？」Agent 会根据问题查询课表、空闲教室或思源学堂，也可以调用你启用的 MCP 工具。

![Agent 根据课程、作业要求和文件准备提交内容](website/assets/mcp-agent.jpg)

- **对话与资料**。回复支持 Markdown、代码和表格。切换页面后对话可以继续，历史会话支持搜索、置顶和按工作区分组。
- **角色与任务**。可以选择角色、引用 Skill，为常用任务保留指令，或在同一会话中切换模型。
- **涉及修改时先预览**。交作业、提交评教或编辑工作台文件前，先核对目标和具体内容，再明确确认执行。提交结果不明时不会自动重试。

### 本机 MCP 接口

也可以在个人页打开 MCP 模式，把选定的校园工具交给正在使用的本机客户端。比如写实验报告时，让客户端查出这门课的作业要求和截止时间，再对照工作台里的文件做检查。

| 工具类型 | 可开放的能力 |
| --- | --- |
| 校园查询 | 课表、成绩、考试、校历、空闲教室、校园卡、图书馆和场馆等 |
| 课程与文件 | 思源学堂活动与附件、网盘文件与容量、工作台课程目录 |
| 写入操作 | 本地课表编辑、作业提交、评教提交、工作台文件编辑、思源网盘管理 |

工具可以逐项开关。只需要查询时，可以关闭全部写入工具。本机接口只监听回环地址，不做请求认证，请勿把端口转发到其他设备。

### 内置插件与桌面设置

插件中心展示随应用发布的内置插件。展开条目可以看到作者、版本、许可和功能说明。启用或关闭插件后，侧栏入口会同步变化。

| 插件中心 | 应用设置 |
| --- | --- |
| ![插件列表、分类与启用开关](website/assets/plugins.jpg) | ![主题色、壁纸与侧栏宠物设置](website/assets/settings.jpg) |

- **学习工具**可以按需开启课程表、预约中心、回放截取、资料库和思源网盘。
- **字体与壁纸**可以分别设置标题、正文和代码字体，调整字号、字距、背景通透度和卡片底色。
- **桌面宠物**可以在主窗口最小化后显示校园通知、Agent 任务进度和更新提醒，点击通知条即可回到主窗口。

## 下载安装

[macOS · Apple 芯片](https://github.com/haiziyao/XJTU-Launcher/releases/download/v0.9.2/XJTU.Launcher_0.9.2_aarch64.dmg) · [macOS · Intel 芯片](https://github.com/haiziyao/XJTU-Launcher/releases/download/v0.9.2/XJTU.Launcher_0.9.2_x64.dmg) · [Windows · x64](https://github.com/haiziyao/XJTU-Launcher/releases/download/v0.9.2/XJTU.Launcher_0.9.2_x64-setup.exe)

支持 macOS 12 及以上版本和 Windows 10 / 11。Windows 需要 WebView2。选包和首次启动说明见[使用指南](docs/guide.md#安装与更新)。

## 架构与依赖

桌面端使用 **Tauri 2**。以查课表为例，Vue 页面通过 Tauri 命令发起查询，Rust 后端读取当前账号的登录状态，向校园服务请求数据，再把课程信息交给页面展示。

| 模块 | 实现与职责 |
| --- | --- |
| [桌面界面](src/features/) | Vue 3 和 TypeScript 按功能组织页面，Vite 负责构建。marked 解析 Markdown，DOMPurify 过滤 HTML，PDF.js 提供 PDF 预览。 |
| [命令与服务](src-tauri/src/) | Rust 命令连接界面与校园服务、工作台和 Agent。Tokio 处理异步任务，reqwest 发送网络请求，Serde 负责数据转换。 |
| [账号与认证](src-tauri/src/identity/) | LoginContext 统一管理账号和会话，使用 xjtu-login-core 对接学校认证和校园服务。 |
| [内置插件](plugins/) | 插件清单声明功能入口和设置，插件随应用发布，启用状态决定侧栏显示哪些入口。 |

校园协议和交互参考了 [XJTUToolBox（仙交百宝箱）](https://github.com/yan-xiaoo/XJTUToolBox)，桌面端使用 Rust 独立实现。回放截取与导出算法移植自 [XJTU-PPT-Capture-Extension](https://github.com/MeowSaint/XJTU-PPT-Capture-Extension)。

当前开发版本为 `0.9.3`。[开发者手册](dev-tools/README.md) · [代码结构](dev-docs/architecture/CODE_STRUCTURE.md) · 完整依赖见 [package.json](package.json) 和 [Cargo.toml](src-tauri/Cargo.toml)。

项目自有代码使用 [MIT](LICENSE)，Login Core 使用 [MITNC-1.0](resources/licenses/xjtu-login-core-LICENSE)，其他代码与素材见[第三方声明](THIRD_PARTY_NOTICES.md)。
