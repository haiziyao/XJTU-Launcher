# XJTU Launcher

交大 Launcher 是为西安交通大学学生开发的桌面应用，支持 macOS 和 Windows。打开主页就能看到下一节课、今天的日程和即将截止的作业。进入课程后，可以查看思源学堂的资料、回放和作业要求，把自己的文件按学期和课程整理在本机。

[下载安装](#下载安装) · [使用指南](docs/guide.md) · [版本记录](docs/releases/README.md) · [开发者手册](dev-tools/README.md)

![交大 Launcher 桌面主页](website/assets/direction-home-v09.webp)

## 主要功能

| 场景 | 可以做什么 |
| --- | --- |
| 课表与日程 | 切换周次、调整本地课表，在经典主页或灵动白板查看日程、待办和学期进度。 |
| 教务与校园生活 | 查成绩、考试、考勤和校园卡余额，按日期和节次找空闲教室，查看图书馆空座和场馆预约。 |
| 思源学堂与工作台 | 查阅课程资料、回放和作业，预览并确认提交内容，把提交的文件归档到对应课程。 |
| 社区与插件 | 在社区广场收藏板块、查找校园站点，按需启用回放截取、思源网盘、字体美化等内置插件。 |
| Agent 与 MCP | 配置模型后用自然语言查询校园信息，也可向本机 MCP 客户端开放选定工具。提交作业、评教和编辑工作台文件前需要预览并确认。 |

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

当前开发版本为 `0.9.3`。完整依赖见 [package.json](package.json) 和 [Cargo.toml](src-tauri/Cargo.toml)。

项目自有代码使用 [MIT](LICENSE)，Login Core 使用 [MITNC-1.0](resources/licenses/xjtu-login-core-LICENSE)，其他代码与素材见[第三方声明](THIRD_PARTY_NOTICES.md)。
