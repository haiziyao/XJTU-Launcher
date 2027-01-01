# 桌面应用更新发布

客户端已接入 Tauri Updater：检查新版、说明、下载进度、签名验证、安装及重启。默认开发构建未配置更新端点和公钥，显示“此构建尚未配置更新服务”；不会将其误报为最新版本。

插件中心没有远端来源，只有应用更新端点需要配置；修改插件启停不会影响应用更新。

## 初始配置（2026-10-22，当前端点见下方镜像说明）

- 更新端点：`https://github.com/haiziyao/XJTU-Launcher/releases/latest/download/latest.json`（仓库为公开仓库，使用 Release 资产中的 latest.json）。
- 更新公钥：`dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IDZCRDUwMjM1QzIzRTVBRkIKUldUN1dqN0NOUUxWYTQ0WlRpUGZWeVg1V21OVDZna1BsdW9kSExSWitYaUNHay9TL2JZU0hkSnIK`
- 签名密钥已在本机生成（`~/.tauri/xjtu-launcher.key`，无密码）；私钥不入仓库，需自行备份并填入 GitHub Secret。丢失私钥后无法再为已发布客户端签名更新。
- 仓库 Variables 与 Secret 已于 2026-10-22 配置完毕，签名构建可跑通。

系统代码签名（Gatekeeper / SmartScreen）尚未配置：macOS 构建自 2026-10-29 起由工作流做 ad-hoc 签名（`APPLE_SIGNING_IDENTITY` 未配置时取 `-`），避免 0.5.1 出现的“已损坏，无法打开”；Developer ID 与公证仍未配置，首次安装仍会提示“无法验证开发者”，需要右键打开。Windows 仍无 Authenticode。步骤见 [SIGNING.md](SIGNING.md)。系统签名不影响自动更新的 minisign 校验。

## 每次发布的顺序

1. **确定范围**。在最新 `dev` 上核对改动，按[开发者手册](../../dev-tools/README.md)更新 `dev-tools/release.json`。日常测试包不改发布版本。经授权的 Owner 可快进直推纯文档或白名单维护到 `main` 后同步 `dev`，此类改动跳过发版。
2. **写版本记录**：按 [模板](../../docs/releases/TEMPLATE.md) 新建 `docs/releases/v<版本>.md`，登记到 [索引](../../docs/releases/README.md)，并把状态写成「最新」。「验证」一节先写计划，发布后补实际结果。自动发版会把这份文件当作 Release 正文，文件缺失或含 `YYYY-MM-DD` 占位符会中止发布。
3. **同步入口**。运行 `python3 dev-tools/release.py sync`，核对 README 下载链接、npm、Cargo 和 Tauri 版本文件，提交后一并检查 `python3 dev-tools/release.py check --base "$(git rev-parse origin/main)"`。
4. **本地验证**：`cargo test`、`npm test`、Clippy（`-D warnings`）、格式检查；再用发布配置构建一次，真机启动 10 秒以上。
5. **冻结并复测**。在最新 `dev` 验证真实登录、关键流程、安装包与升级，记录完整实测 SHA、设备、结果和未验证项。发布期间暂停合入其他改动。
6. **审批并合并**。取得负责人同意后才从同仓 `dev` 提 PR 到 `main`。Owner 可直接合并该 PR，其他协作者须取得 Owner 对当前 SHA 的批准。追加提交后重新复测和确认。合并时保留合并提交。
7. **自动发版**：`main` 更新后 `release.yml` 自动执行：版本与记录检查 → 测试与静态检查 → 三平台串行构建 → macOS 启动冒烟 → 完整资产与 `latest.json` 校验 → 正式发布并标记 Latest。已有同版本正式 Release 时跳过，所以同版本的其他 `main` 提交不会重复发版。
8. **发布后核对**：下载 Release 资产，检查 macOS 应用包签名（`codesign --verify --deep --strict`）、`Info.plist` 版本、双架构启动、DMG 校验和，以及全部资产的 `sha256` 与 GitHub 摘要一致。
9. **核对镜像**。检查 `oss` 任务和线上 `latest.json` 的版本、下载链接、签名与说明。确认官网和 GitHub Release 对应同一版本。
10. **收尾**。把真实结果记入[验收清单](../../acceptance_list.md)和版本记录，保留未验证项。将 `main` 同步回 `dev`。
11. **撤回时**：删除 Release 与标签、删除镜像目录，把版本记录状态改为「已撤回」并写明原因与替代版本，再更新 README 与索引。

## 自动发版（`main` 更新）

`.github/workflows/release.yml` 在推送到 `main` 后运行。先区分文档、维护与应用改动。仅应用改动进入发布流程，并复核关联 PR、合并来源、Owner 权限或审批及版本增量。

- `prepare`：读取 `src-tauri/tauri.conf.json` 的版本，要求 `docs/releases/v<版本>.md` 存在且没有模板占位符；已有同版本正式 Release 时输出 `publish=false`，后续任务全部跳过。
- `verify`：在 Linux 上跑 `npm run format:check`、`npm test`、`npm run build`、`cargo test`、`cargo clippy -D warnings`。
- `release`：三平台串行构建，`tauri-action` 只写草稿，避免发布未齐的资产；Release 正文取版本记录文件。
- `oss` 在配置镜像后上传草稿资产并生成更新清单。
- `publish`：等三平台全部成功后，校验 8 个安装包 / 更新包与 `.sig` 和 `latest.json`，再通过 GitHub API 把草稿改为正式 Release，并标记 Latest。

失败时草稿会保留，修复后重新运行工作流即可续传；不会出现只有部分平台就对外发布的正式版本。重跑前核查原运行、当前 `main` 与线上状态。标签由 `tauri-action` 按版本创建，不再手工打标签。

## 首次部署

1. 使用 Tauri signer 生成发布密钥；私钥只存入发布系统的 Secret，公钥供客户端编译使用。
2. 更新地址目前写死在 `.github/workflows/release.yml`（P0 临时 HTTP），只需在仓库 Variables 中设置 `XJTU_UPDATE_PUBLIC_KEY`。可选设置 `XJTU_PLUGIN_SERVER`。
3. 在 Secrets 中设置 `TAURI_SIGNING_PRIVATE_KEY` 和相应的 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`。不把私钥写入仓库。可选设置 `APPLE_SIGNING_IDENTITY`：留空时 macOS 用 `-` 做 ad-hoc 签名；拿到 Developer ID 证书后填证书名（配合 [SIGNING.md](SIGNING.md) 的导入步骤）。
4. 保持 `package.json`、`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json` 的版本一致。
5. 通过已审批的发版 PR 触发 `Signed desktop release` 工作流，构建 macOS Apple Silicon、macOS Intel 和 Windows x64，生成带签名的更新包、更新 JSON 与 Release。公钥配置必须已包含在用户当前安装的客户端中。

工作流把三个平台串行执行（`max-parallel: 1`）。`tauri-action` 无法按 tag 查询草稿，只能取发布列表里第一个同名草稿，并行 job 会各自新建草稿并把资产分散上传，导致每个草稿都缺平台、`latest.json` 只有部分 `platforms`。最终的 `publish` 任务会确认资产齐全后才发布，所以失败重跑时先保留草稿、补齐资产，不要手动发布残缺草稿。每次构建都会先读出已有 `latest.json` 再合并平台，挂到同一个草稿上即可得到完整清单。

工作流调用 `tools/prepare-release.mjs`，生成开启 `bundle.createUpdaterArtifacts` 的临时 Tauri 配置。普通 `npm run app:build` 保持可本地构建，无需发布密钥。更新相关环境变量也通过 Rust 编译进入客户端，不允许用户更改插件源时连带修改。

GitHub Releases 公共仓库可将更新端点配置为发布资产中的 latest.json；若仓库私有，应使用用户无需 GitHub 凭据即可访问的自有公开更新托管。更新清单中的平台名称、下载 URL 和 `.sig` 内容由官方 Tauri Action 生成。清单里的下载 URL 是 `api.github.com/.../releases/assets/{id}` 形式，客户端下载时会带 `Accept: application/octet-stream`，公开仓库正式发布后可匿名下载。签名构建已于 2026-10-22 跑通，但尚无正式发布的版本，跨版本更新仍未实测。

## 无法访问 GitHub 的用户 / 镜像更新源

应用更新默认读取内置更新地址。2026-11-23 起该地址为 `https://xjtu-launcher.cn/latest.json`，由 nginx 交给 OSS 下载网关并 302 到私有 Bucket（P0，见 [P0.md](P0.md)）；0.5.x–0.7.0 的旧 HTTP 路径会继续转发到同一清单。用户在「应用设置 → 软件更新 → 更新源」可填写其他 HTTPS 镜像地址（不能含账号密码、不接受 HTTP），留空则使用内置地址。

镜像需要同时提供：

1. `latest.json`，其中的 `platforms[*].url` 必须指向镜像自己的安装包，而不是 GitHub 的 `api.github.com/.../assets/...`；
2. 各平台安装包 / 更新包与 `.sig`，内容与签名必须和原发布一致。

只有镜像 `latest.json` 而下载地址仍指向 GitHub 时，检查更新能通过但下载仍会被网络挡住。镜像部署完成后，在客户端填入 `https://<镜像>/latest.json` 并点击「检查更新」即可验证。

### HTTPS 更新与旧版兼容

旧版 HTTP 仅保留兼容入口。新端点在配置、设置页和发布脚本中均须使用 HTTPS，详见 [P0](P0.md)。发布前用发布配置启动 macOS 应用并确认进程存活至少 10 秒。Windows 需要真机安装和启动验证。

### 历史镜像记录（2026-11-08）

更新清单与安装包都在私有 OSS Bucket `xjtu-launcher`，经下载网关提供：

- `http://8.152.100.169/latest.json`：nginx → `127.0.0.1:8787` → 私有 OSS 根目录的清单；`platforms[*].url` 指向 `http://8.152.100.169/download/v<版本>/`，由网关 302 到签名地址。
- `oss://xjtu-launcher/v0.5.2/`：两个 `.dmg`、两个 `.app.tar.gz`、`_x64-setup.exe` 及各自的 `.sig`。
- 0.5.x 客户端内置的旧路径 `/xjtu-launcher/latest.json` 由 nginx 精确匹配转发到同一清单；`/srv/xjtu-launcher/public/` 的静态文件保留作回退。
- 限流：每个 IP 每分钟 120 次、最多 50 个并发（只挡脚本）；浏览器 Cookie 配额默认每 10 分钟 20 次，超出网关返回 429。`latest.json` 不按 IP 限流。

v0.5.2 上线时逐个文件与 GitHub Release 的 `sha256` 比对通过；从网关完整下载后哈希一致。实测：直连 OSS 未签名对象 403、网关密钥无写权限（PutObject 403）、签名 302、`Range` 206、同 IP 第 7 次起 429。

下一版起不再手动上传：`release.yml` 的 `oss` job 把草稿资产传到 `oss://xjtu-launcher/v<版本>/`，按 `OSS_PUBLIC_BASE` 改写清单后上传到 Bucket 根目录，上传成功才发布；GitHub 变量与 Secrets 已配置。`website/downloads.json` 不参与自动改写，发版后要手动更新版本、日期、大小与 SHA256，并重新部署官网。

`tools/upload-oss.mjs` 同时把 `docs/releases/v<版本>.md` 的全文写进清单的 `notes`，与 GitHub Release 说明保持一致（应用更新弹窗显示的就是这段）。v0.7.0 及更早的清单 `notes` 为空；需要补时手动触发 `Repair latest.json` 工作流（`.github/workflows/repair-latest.yml`），填版本号即可，它只重写 Bucket 根目录的 `latest.json`，不动已上传的安装包与平台 URL。

## 发布后

- 更新 README「下载安装」里的三条直达链接到新版本的资产名（`vX.Y.Z` 与文件名都含版本号）；否则首页按钮会指向旧版本。
- 在 GitHub Releases 页面确认新版本已标记为 Latest。
- 把 `docs/releases/v<版本>.md` 的「验证」改为实际结果，登记到索引并在 `docs/README.md` 指向最新版本。

## 运行行为

启动后按用户选项自动检查；手动检查位于“应用设置 → 软件更新”。下载与状态保存在 Rust 运行时，切换页面不会中断。安装与重启前尝试取得校园任务、账号操作和插件安装锁，已有操作未结束则提示稍后重试。macOS 安装完成后由用户选择重启，Windows 由安装程序按 Updater 机制退出并更新。

未来 Agent 有实际运行任务后，必须把任务锁接入更新前检查，不能宣称目前已经覆盖尚不存在的 Agent 运行时。

2026-12-26 至 27 日，在同一台 Apple 芯片 Mac 的独立目录中，使用正式包依次在线更新 0.8.2 → 0.9.0 → 0.9.1。两次均选择「稍后」，退出后按原隔离配置重开。侧栏偏好保留，第二次更新后仍沿用已选的白板，手绘提示未重复。

2026-12-27 另用两份独立的 0.9.1 正式包在线更新至 0.9.2。退出后手动重开和更新器内的「重新启动」均通过。后者确认旧进程退出、新进程从同一应用目录启动，版本与配置均符合预期。Windows 用户真机升级仍待验证。详见[验收清单](../../acceptance_list.md#桌面端与插件)。

在 macOS 上从临时目录启动验收副本时，先用 `realpath` 解析应用路径。此次直接从含符号链接的 `/tmp` 启动，Tauri 返回「更新配置无效」。改用同一目录的真实路径后，旧版与新版均能检查更新。保留 Tauri 的路径检查。

参考资料包括 Tauri Updater 官方文档与 `tauri-apps/tauri-action` 官方 README。
