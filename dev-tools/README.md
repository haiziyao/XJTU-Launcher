# XJTU Launcher 桌面端开发者手册

开发版本见[项目首页](../README.md)，待办与验收见[当前交接](../dev-docs/handoff.md)。应用发布版本由 [release.json](release.json) 管理。日常开发不用改包号。

## 1. 从 dev 开始

首次开发按[开发须知](../dev.md)准备 Node、Rust 和系统依赖。先核对工作区，保留未提交改动。以下命令使用 Bash 或 Git Bash，检查脚本使用 Python 3。

```sh
git status -sb
git fetch origin
git switch dev
git pull --ff-only origin dev
sh dev-tools/install-hooks.sh
npm ci
git switch -c course-filter
```

最后一步可选。有写权限可以直推 dev，其他贡献者向上游 dev 提 PR。安装脚本保留已有钩子。已有同名钩子时把 [commit-msg](hooks/commit-msg) 和 [pre-push](hooks/pre-push) 中的检查接入现有脚本。

## 2. 提交和自测

普通提交和 PR 标题采用 `[开发版本] 类型(范围): 具体改动`，如 `[0.9.3] fix(campus): 修复切换周次后课表未刷新`。范围可省略，可用小写英文、数字、下划线和短横线。类型可选 feat、fix、docs、refactor、perf、test、build、ci、chore、style、revert。切换开发版本时先修改根 README，同一笔提交使用新版本。每条提交按自身快照校验，合并提交跳过，PR 标题由评审人检查。

```sh
python3 dev-tools/release.py check
python3 -m unittest discover -s dev-tools
git diff --cached --check
python3 dev-tools/commits.py --range origin/dev HEAD
```

逐项暂存，单独检查新增文件。禁止提交凭据、真实账号数据和私有资源。按[开发须知](../dev.md)运行相关前端、Rust 和平台测试。PR 写明实测完整 SHA、设备、结果、未验证项与恢复办法。直推后的 CI 失败需追加修复，不会自动撤回提交。

## 3. 隔离验收包

运行 `./dev-tools/build.sh` 构建当前平台，也可传入本机平台名 macos、windows 或 linux。产物在 `src-tauri/target/debug/bundle/`，使用按包版本隔离的设置目录。测试包不签发正式更新。

在 GitHub Actions 选择 Desktop Build、目标分支及 macOS、Windows、Linux 或 All。构建产物保留 7 天。记录构建 SHA，区分自动化测试、真机、真实账号和用户验收。

## 4. 哪些改动会发版

| 改动范围 | 检查和发布行为 |
| --- | --- |
| 纯文档 | 跑提交、版本与工具测试，跳过三平台构建 |
| [维护白名单](scope.py)内的脚本和工作流 | 集成时跑三平台检查，不涨包号、不签名、不上传 |
| 其他改动，包括混入应用、资源或发布清单 | 集成检查，合入 main 前必须增版并走发版审批 |

普通分支推送只跑轻量检查，dev、main 推送及以它们为目标的 PR 执行集成规则。维护由 Owner 明确获授权后从最新 main 单独准备，先执行 `python3 dev-tools/scope.py origin/main HEAD`，只允许 docs 或 tooling 快进直推 main。随后将 main 合回 dev。其他成员走 PR。禁止删除或强推 main。

## 5. 发布桌面端

1. 确定范围，暂停合入无关功能。按[模板](../docs/releases/TEMPLATE.md)写版本记录，在[发布索引](../docs/releases/README.md)标出唯一最新版本。更新 release.json 中的 version。
2. 执行下列命令，同步五份包版本文件与首页下载链接，核对差异后提交到 dev。官网清单与镜像按[发布指南](../dev-docs/operations/RELEASING.md)核对。
3. 在最新 dev 复测安装、升级、登录和受影响功能，取得负责人同意后从同仓 dev 向 main 提 PR。通知仅在获授权后发送脱敏摘要与链接。
4. 等待必需检查通过。Owner 可用 `./dev-tools/merge.sh PR编号 已审完整SHA` 合并自己的发布 PR。其他协作者合并须有 Owner 对当前提交的批准。使用 Create a merge commit，保留 dev。追加提交后重新测试和审批。
5. 跟踪 Signed desktop release 的签名、草稿、镜像和公开发布结果。核对 GitHub Release、官网、更新清单与安装包，失败时先查实际状态再决定是否重跑。只推标签或直推应用代码不会发版。

```sh
git fetch origin
python3 dev-tools/release.py sync
python3 dev-tools/release.py check --base "$(git rev-parse origin/main)"
git diff --check
```

## 6. 维护规则

[历史保护](rules/preserve-main.json)禁止删除和强推 main。[审批规则](rules/require-ci.json)要求同仓 dev、工具检查、集成检查和 [Owner](../.github/CODEOWNERS) 评审，只有指定 Owner 可绕过审批规则。用 `gh api repos/haiziyao/XJTU-Launcher/rules/branches/main` 核对生效规则。更改工作流名称时一并核对必需检查。

本手册源稿为 README.md。安装 npm 依赖后运行 `node dev-tools/render.mjs` 更新离线版。
