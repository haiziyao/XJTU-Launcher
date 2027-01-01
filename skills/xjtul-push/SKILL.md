---
name: xjtul-push
description: 提交、推送、合并分支与发布 XJTU Launcher 时使用。包含多人协作分支流程、提交身份、推送前检查、PR 与 Owner 审批、版本号、Release 记录和 OSS 更新。
---

# 推送、合并与发版

## 分支流程

先查 `git branch -a` 与根 README。自建分支合回 dev，或有写权限时直推 dev。按[开发者手册](../../dev-tools/README.md)安装钩子并检查提交。

## 提交身份

提交前确认使用的是**你自己的** Git 身份，不要使用项目维护者或他人的姓名、邮箱：

```sh
git config --show-origin --get user.name
git config --show-origin --get user.email
```

没有配置时，用自己的信息设置仓库级配置：

```sh
git config --local user.name "<你的名字>"
git config --local user.email "<你的邮箱>"
```

不要把任何人的真实姓名、邮箱写进共享文档、skill 或提交模板。

不要提交密码、Cookie、API Key、令牌、私钥、`~/.xjtu-launcher/auth.json` 或真实账号数据。

## 推送前检查

至少跑与改动相关的检查；较大一批修改统一执行：

```sh
npm test
npm run build
npm run format:check
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo clippy --locked --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
```

只改文档时也检查链接和图片路径。确保没有把未提交的调试代码、临时截图、真实账号信息带进提交。

## 提交与推送

逐项暂存并核查 `git diff --cached --check`。普通提交和 PR 标题遵循 `[开发版本] 类型(可选范围): 具体改动`。推送前执行 `python3 dev-tools/commits.py --range origin/dev HEAD`。

Owner 经明确授权可快进直推纯文档或白名单维护到 main 并同步 dev。禁止删除或强推 main。应用发版先按手册同步版本文件、发行说明和下载链接，复测 dev 后取得负责人同意，提同仓 dev → main PR。Owner 合并或批准最新实测 SHA。追加提交后重新确认。核对签名、GitHub Release、官网和 OSS 镜像结果。

## 发版前最后确认

- 版本号五处一致。
- `docs/releases/v<版本>.md` 存在、无占位符、已登记索引。
- README 下载链接、`website/downloads.json`、`latest.json` 预期一致。
- 三平台构建成功；macOS 启动冒烟通过；Windows 至少说明是否真机验证。
- 没有把“代码实现”写成“用户验收”。
