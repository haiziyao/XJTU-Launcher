# 校园登录运行时

2026-11-25 起，所有校园功能共用同一个 `LoginContext`，不再各自读写 `auth.json`。

## 0.9.0 开发版的请求分流

`run_school_query` 在缓存未命中时按查询和账号分流。桌面端和 Agent 共用这个入口。

| 条件 | 处理方式 |
| --- | --- |
| 已保存密码，查询思源课程、活动列表、活动详情、提交记录、概览或待办 | `CoreSession` 复用 `xjtu-login-core` 的 Service 和请求器 |
| 已保存密码，本科成绩或考试 | 由 Core 自动选路和认证，Launcher 保留教务分页、字段映射和移动教务成绩补充 |
| 未保存密码、研究生教务、其他站点 | 继续使用现有站点会话和下文的续期流程 |
| 已保存密码，思源网盘全部类型按创建时间倒序、关键词分页、已用空间 | `extension().drive()` 读取，虚拟目录、分片映射与 WebDAV 由 Launcher 处理 |
| 交互登录、嵌入式浏览器、网盘其他筛选与排序、配额、文件传输和写入、作业提交和团队协作 | 保留 Launcher 的交互和 Cookie 传输流程，写入不自动重放 |

`LoginContext` 为同一账号代次按需创建一个 `AccountContext`。切号、删除、忘记密码或重新认证时清除旧实例的凭据，结果写入缓存前复核账号代次。后端请求使用固定的 `xjtu-login-core` 标识，交互登录和 Core 按账号与设备名称派生 Visitor ID。旧安装首次使用可能再次触发学校验证。

Core 0.3.0 的网盘目录只含编号、名称、目录标记、大小和父目录编号，创建时间、更新时间和引用次数保持未知。删除预览无法据此提示引用数量，仍可按文件查询关联处。扫描目录时若缺少总数，按满页继续，最多 50 页。Core 失败直接返回原因，避免用另一套会话重放请求。思源活动和作业记录使用 `learning()`，课程列表仍通过请求器保留学期、日期和教师信息。

Core 0.3.0 按请求目标处理 Auto 选路与认证，不做全局校园网探测。账号记录的通道不作为强制策略；`mode_for` 仅预计通道，实际通道以响应扩展 `AccessMode` 为准。后台只接受唯一匹配的学籍选项，遇到短信等交互要求会返回错误，不自动发短信，也不再调用旧续期逻辑。桌面端未接入旧 Cookie 导入或交互挑战接续接口。

## 为什么

旧实现每次查询都 `accounts::load` 读盘，刷新函数各自 load-modify-save，只用 `auth_lock` 串行写。问题是：

- 一次请求里读到的会话可能已被别的页面刷新；
- 多个页面同时发现过期时会重复登录；
- 新增加的服务只能再写一套“过期判断 + 重登”；
- 刷新写回分散，无法保证“谁刷新都用同一份真相”。

## 位置

| 文件 | 职责 |
| --- | --- |
| `src-tauri/src/identity/context.rs` | `LoginContext`：唯一内存状态、账号代次、每服务单飞锁与修订号 |
| `src-tauri/src/commands/session.rs` | 各服务 `renew_*`、统一 `Service` 分类与 `renew` 分发 |
| `src-tauri/src/commands/school.rs` | 读查询入口；一次失败后按服务续登并重试一次 |

## 状态

```rust
LoginContext {
    path: PathBuf,                 // ~/.xjtu-launcher/state/campus-accounts.enc（经 vault）
    book: RwLock<Book>,            // auth.json 的唯一内存副本
    active_id: RwLock<Option<String>>, // 供同步缓存路径读取
    generation: AtomicU64,         // 账号代次；切换/登录后递增
    revisions: Mutex<HashMap<service, u64>>, // 每服务会话修订号
    flights: Mutex<HashMap<service, Arc<Mutex<()>>>>, // 单飞锁
}
```

- 启动时 `setup` 只加载一次；数据目录不可用或文件损坏时进入 `unavailable` 状态，应用照常启动，读取时返回具体错误，写入拒绝执行，避免覆盖原文件。
- `Book { activeId, accounts }` 仍是持久化结构；每个 `Account` 保存主 CAS 会话、`directCookies`、`sites[服务]` 与可选密码。

## 读

- 业务查询调用 `ctx.snapshot()`，拿到 `(Account, generation)` 的克隆。
- 不再在查询期间持锁；账号切换由 `generation` 拦截。
- 同步路径（例如缓存目录归属）用 `ctx.active_id()`。

## 写

所有写入走两个入口，并在同一个写锁内完成“校验 + 修改 + 持久化”：

- `patch_account(id, expected_generation, f)`：只改一个账号；代次不符直接拒绝。
- `mutate_book(f)` / 账号生命周期方法（`upsert`、`switch`、`remove`、`logout`）：改整个 book 并递增代次。
- `set_site(account_id, generation, service, session, portal)`：刷新某个服务的会话，成功后递增该服务修订号。
- 保存失败时内存保持旧值；只有 `accounts::save` 成功后才替换内存副本。

网络登录**不持有**上下文写锁。写锁只在最后写回时短暂获取。

## 自动重登

读查询路径（`run_school_query`）在请求前记录 `revision(service)`；请求返回登录失效时：

1. 取该服务的单飞锁；若等待期间修订号已变化，说明别人刚刷新过，跳过登录；
2. 从 `ctx.credentials()` 取保存的密码与模式，执行原有的服务登录；
3. `set_site` 写回并递增修订号；
4. 重新取快照，确认账号未切换，重试原查询一次。

只在错误属于明确的“会话失效/未登录”时触发；网络错误、格式变化、业务拒绝不会触发密码登录。

## 网络环境与访问线路

`check_network`（启动后自动执行，也可手动自检）先探测直连，再探测 WebVPN。探测到的可用线路与账号 `mode` 不一致时自动切换：

- 保存的会话在新线路上仍可用：只更新 `Account.mode`，不重新登录；
- 不可用但保存了密码：按当前网络重新登录，登录入口本身也会探测线路；
- 没有可用会话、也没有密码：返回“请重新登录”，不静默改 `mode`。

切换成功后发出 `campus-auth`，前端重新读取账号并刷新课表与缓存。

2026-11-28 之前直连一直不可用的根因是教务入口（`bk-kq.xjtu.edu.cn`）的响应头里带中文注释，hyper 会因此把整个响应判为解析失败；登录探测每次都回退 WebVPN。`Transport` 与 `network::probe` 现在忽略非法响应头（`http1_ignore_invalid_headers_in_responses`），状态码、`Location` 与 `Set-Cookie` 不受影响。

2026-11-28：图书馆登录已改为经 `org.xjtu.edu.cn` OAuth，重定向里有一段明文 HTTP 地址。`Transport::follow` 会把受信任主机的明文跳转升级为 HTTPS 后再请求，既不放行明文请求，也不会因跳转地址被拒而登录失败。

## 写操作边界

- 评教提交、作业提交、场馆预订/取消、请假申请、工作台编辑等写操作**不自动重试**；它们只在执行前取会话，结果不明时按原规则提示用户核对。
- 自动重登只服务于读查询。
- 主会话自动续登不关闭校园窗口、不弹“已刷新”提示；用户手动刷新仍保留原行为。

## 服务映射

| Service | 触发续登的错误 | 续登方式 |
| --- | --- | --- |
| Main | 校园会话/教务/研究生/请假/考勤失效 | CAS 密码登录，保留 sites/direct/password |
| Direct | 校园卡登录态失效 | 直连 CAS，写 `directCookies` |
| Profile | 学籍登录失效 | Hello OAuth，写 `sites.profile` |
| Lms | `LOGIN_EXPIRED` / `LOGIN_REQUIRED` | LMS CAS，必要时先续 WebVPN |
| Fitness | `sports::IDLE` | 体测 CAS + launch 交换 |
| Venue | 场馆登录失效 | 场馆 OAuth |
| Library | 图书馆登录失效 | 图书馆 CAS |
| Textbook | 教材中心登录失效 | 超星会话 |
| Coupon | 加餐券登录失效 | 加餐券 OAuth |
| Portal | 门户登录态失效 | 网通办 CAS |
| Gste | 研究生评教登录失效 | GSTE CAS |

## 双线路会话（2026-11-29）

- 主会话登录时同时注册 WebVPN portal 会话：直连模式登录后额外做一次 portal 登录，写入 `webvpnCookies`；WebVPN 模式则直接把主会话的 cookie jar 记为 portal 会话。这次附加登录是尽力而为，遇到验证码 / MFA 时留空，不影响直连登录结果。
- 主会话续登时同样重新注册；如果附加登录失败，保留原来的 `webvpnCookies`，不会因为一次续登丢掉 VPN 线路。
- 社区接口（ApiHub）的线路顺序固定为 **校内直连 → WebVPN → 云端**。WebVPN 这一级只要求存在 portal 会话，不再要求账号 `mode` 是 WebVPN；校内路由器封掉 10 网段、直连探测失败时，会自动走 VPN，而不是直接落到云端。
- 旧账号没有 `webvpnCookies` 字段，读取时默认空；WebVPN 模式的旧账号仍按 `mode` 回退使用主会话 jar。
- 仍未覆盖：portal 会话在社区接口上过期时不会即时续登，请求会落到云端，直到下次主会话续登重新注册。

## 验证

- `commands/session.rs` 单元测试覆盖服务键唯一性、明确失效触发、格式/网络错误不触发。
- `cargo test`、`cargo clippy --all-targets -- -D warnings` 通过；本次改动的文件已 `rustfmt`。
- 真实账号的自动续登与多页面并发尚未逐项真机验收；验收时重点检查：多个页面同时过期只登录一次、刷新后其他页面无需重开、切换账号时旧请求被丢弃。
