# XJTU-Launcher：Claude Code 工作提示

**硬约束见 [AGENTS.md](AGENTS.md)，细则见 [dev-docs/CONVENTIONS.md](dev-docs/CONVENTIONS.md)。** 本文件只列最容易犯的错，开工前花两分钟扫一遍。

## 开工前

读：`dev.md`、`todo_list.md`、`acceptance_list.md`、`dev-docs/README.md`、`dev-docs/DEVELOPMENT.md`、`dev-docs/planning/need-do.md`。
`dev-docs/archive/` 是历史讨论，不能用旧记录覆盖后来明确的用户决定。

## 八条最容易犯的错

1. **登录态不许让用户手动做。** 缺会话或已失效，先调 `commands/session.rs` 的 `renew_*_session` 自动续期一次；禁止提示「请先打开某页面/先登录某站点」。续期失败要说明缺的是保存密码、验证码还是学籍授权。
2. **已有能力就用，别重写。** 思源登录、图书馆续期、课程同步都已有现成函数；先搜 `commands/session.rs` 和 `commands/school.rs`。
3. **网络基址只走统一入口。** ApiHub 请求走 `entrypoint_chain`（校内直连 → WebVPN → 云端）；禁止硬编码 `api.xjtu-launcher.cn`、`pi.xjtu-launcher.cn` 或 IP。
4. **错误必须带原因。** 服务端错误信封要有 `message`；客户端优先展示它，禁止只回「HTTP 500」「操作冲突」这种兜底文案。
5. **不许假成功。** 后台保存失败时，不能同时提示「已保存/已删除」；落盘以服务端确认为准。
6. **界面只用组件库。** 按钮 `UiButton`/`UiIconButton`、弹窗 `SettingsDialog`、下拉 `MenuSelect`、列表 `SettingGroup`/`SettingRow`/`ListItem`/`DataTable`；颜色只用 token，禁用态交给组件，不手写 `opacity`。
7. **每个限制三处对齐。** 上传/下载的体积、超时、重试要同时落在 Rust、服务端 nginx（`client_max_body_size`）、前端预检，数值一致。
8. **验收要分清楚。** 代码实现 / 自动测试通过 / 真实账号或真机验证 / 用户验收，四者不能混着说；没验证就明说没验证。

## 提交前自查

- [ ] 新开的会话路径走 `LoginContext`，没有直接读 `auth.json`
- [ ] 没有新增硬编码域名或 IP
- [ ] 新接口/新命令的错误路径能说清原因
- [ ] 新 UI 没有自绘按钮、弹窗、下拉、颜色
- [ ] 写操作的「成功」以前端收到服务端确认为准
- [ ] 设计改动有参考图与用户同意
- [ ] 分支是从 `git branch -a` 确认的，没有假设
