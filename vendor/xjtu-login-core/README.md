# XJTU-Login-Core

西安交大校园服务的登录与数据访问内核。Cargo 包名为 `xjtu-login-core`。每个账号使用一个 `ContextLogin`，从这个上下文获取业务 API 或通用请求器。

## 登录与选路

```rust,no_run
let mut ctx = ContextLogin::new(username, Some(password));
// ctx.set_allow_webvpn(false);   // 仅允许直连
ctx.login().await?;

let courses = ctx.api().lms().courses().await?;
let direct = ctx.api_direct();
let webvpn = ctx.api_webvpn()?;  // 关闭 WebVPN 时返回 WebvpnDisabled
```

- `login()` 同时准备直连和 WebVPN；各自建立基础会话并依次验证该路由下的已支持站点。整个预热最多 30 秒，目前包括正式版与内测版思源学堂。
- `api()` 按站点优先选择可用直连。直连预热失败且 WebVPN 可用时，第一次业务请求就通过 WebVPN 发出。已发送的读取遇到网络故障时可在另一条已就绪路由重试一次。写操作只在发出前选路。
- `api_direct()` 与 `api_webvpn()` 使用相同的业务方法并固定路由。关闭 WebVPN 会清除这条路由的会话，之后的预热与受控请求都跳过该路由。
- `gateway_status(mode)`、`service_status(mode, service)` 提供诊断。一个站点失败时，通过已有会话可继续访问其他站点。验证码、MFA 和学籍选择以结构化错误交给调用方。
- `import_cookies()` 和 `export_cookies()` 按路由处理内存会话。调用方负责保存快照，并可以用 `set_device_id()` 复用 Launcher 已分配的设备标识。

`set_mode()` 可固定 `api()` 的默认路由，`use_auto_routing()` 恢复自动选择。`use_webvpn()` 专门预热 WebVPN 并将默认入口固定到该路由。

## 模块职责

| 模块 | 职责 |
|---|---|
| `context` | 账号入口、路由选择、登录预热调度和 API 入口 |
| `session` | 路由各自的 Cookie 会话、站点预热结果和续期协调 |
| `auth` | CAS 凭据登录、WebVPN 门户认证和站点验证 |
| `transport`、`webvpn` | HTTP 客户端、访问地址解析、重定向限制与 WebVPN 映射 |
| `http` | 请求和响应格式、会话失效判断、读取续期与选路重试 |
| `api` | 各服务的接口路径、参数和数据 |
| `constants`、`error` | 服务地址与公共错误类型 |

通用请求可通过 `api.requester().value(url)` 发送。`raw()?` 返回选定入口的底层客户端，自动入口下使用直连。`raw_for(url)?` 同时返回按站点选中的客户端和实际地址。拿到底层客户端后，调用方自行控制后续 HTTP 请求。

## 校园邮箱

`ctx.api().mail()` 提供邮箱 SSO、收件箱未读数、文件夹、分页列表、正文与附件接口，也支持确认后发信。统一登录在剩余时限内预热一条邮箱线路。需要单独建立会话时，调用 `mail.login().await?`。固定入口继续用 `api_direct()` 或 `api_webvpn()?`。

`open_message()` 会标为已读。发信只在明确确认后投递一次，结果不确定时返回 `MailSendUncertain`。详见[邮箱实现与接口](docs/api/mail.md#crate-实现)。

## Launcher 校园业务

Launcher 可以通过 `xjtu_login_core::campus` 使用宽接口。旧帐号格式通过 `launcher::accounts::Account` 直接反序列化，Cookie 和站点令牌由应用保管。

| 入口 | 能力 |
|---|---|
| `launcher::auth::Login` | 本科 / 研究生校园认证，自动选路或指定直连 / WebVPN，处理验证码、身份选择及学校支持的 MFA 流程 |
| `launcher::session::{prewarm, renew}` | 登录后预热适用站点及按服务续期，保留 Launcher 的账号快照格式 |
| `campus::read()` | 本研教务、课表和考勤、思源学堂、校园卡、学籍、图书馆、体育、场馆、请假、教材、加餐券、门户与公开校园信息 |
| `campus::operate()` | 作业、图书馆、场馆、请假及体测操作的预览和确认提交。评教使用同模块的本科 / 研究生评教管理器 |
| `apihub::ApiHub` | 社区登录、论坛、Team Work 和其他 ApiHub 请求，支持校内直连、WebVPN、云端入口 |

```rust,ignore
use xjtu_login_core::campus::{read, Query};

let grades = read(Some(&mut account), Query::Grades { term: None }, device_id).await?;
let floors = read(None, Query::LibraryFloors, device_id).await?;
```

详见[Launcher 接入清单](docs/tasks/02-launcher-coverage.md)。

## Launcher 接入边界

| Launcher 来源 | 内核职责 | Launcher 职责 |
|---|---|---|
| `identity/auth.rs` | CAS 与门户认证，识别需要用户参与的环节 | 认证交互和设备标识 |
| `identity/context.rs`、`commands/session.rs` | 路由各自的内存会话、按服务更新 | 账号切换、账号和快照的持久化 |
| `core/network.rs` | 路由、Cookie、重定向 | 应用配置和 WebView |
| `school/`、`features/` | 请求参数和响应转换 | 界面、功能权限和文件管理 |

## 验证

从环境变量提供 `XJTU_USERNAME` 和 `XJTU_PASSWORD`，运行 `cargo run --example login` 读取思源学堂资料和课程数。示例只输出课程数。

真实校园账号、各路由以及 Launcher 应用内的替换联调仍待验收。Launcher 的校园业务以 `campus` 和 `apihub` 宽接口为接入入口。

详见[任务 01](docs/tasks/01-port-login.md)。项目采用 [MIT](LICENSE) 许可。
