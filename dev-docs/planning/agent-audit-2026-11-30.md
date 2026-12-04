# Agent 同类隐患审计（2026-11-30）

起因：Team Work 文件授权要求用户手动打开思源学堂，而项目里早有 `renew_lms_session`；随后又发现 409 错误丢失原因、弹窗未复用组件等问题。本文件记录全仓审计结果，供后续修复参考。规则已写入 [AGENTS.md](../../AGENTS.md) 与 [CLAUDE.md](../../CLAUDE.md)。

## 高优先级

| 位置 | 问题 |
|---|---|
| `src-tauri/src/features/http_panel.rs:489-541` | 接口调试面板直接读站点会话，缺失时提示「请先打开对应页面刷新」，而这些服务都有 `renew_*_session` |
| `src-tauri/src/commands/lms.rs:9,27,52` | `lms_open_file` / `lms_save_file` / `lms_replay_videos` 不续登，会话过期直接失败 |
| `src-tauri/src/commands/workbench.rs:502`、`commands/school.rs:1028,1056,497-506` | 同步、归档、课程列表、GSTE 列表绕过「快照 + 代次 + 续登一次」 |
| `src-tauri/src/features/admin.rs:110-114` | 管理员命令只回「社区服务请求失败（HTTP xxx）」，丢服务端原因 |
| `src-tauri/src/core/network.rs:619-628` | 共享 `json()` 把服务端 `message` 吞成通用文案，所有校园接口受影响 |
| `src/features/plugins/PptCaptureView.vue:256-298,833-895` | 后台保存失败仍提示「已删除 / 已保存」 |
| `src-tauri/src/features/community_auth.rs:289-332` | WebVPN 过期返回的登录页 200 被当成成功，既不降级也不报错 |

## 中优先级

- 社区 token 不自动续登：`features/admin.rs:19-34`、`features/teamwork.rs:153-167`，建议收口到 `community_ensure_token()`。
- `features/community_auth.rs:203-222` 的 `webvpn_cookie` 不校验过期、不续登。
- `commands/accounts.rs:30-35` 丢弃 `LoginContext` 加载错误，凭据损坏被显示为「未登录」。
- `commands/timetable.rs:80`、`commands/session.rs:712`、`PptCaptureView.vue:1096`：把初始化动作转嫁给用户。
- Team Work 存储接口字段未归一化且无原因：`features/teamwork.rs:936-955,1151-1176`。
- 批量同步只返回失败数量：`school/lms.rs:907-932`、`commands/workbench.rs:513,559`。
- 登录判定用中文子串：`commands/session.rs:68-108`、`campus/campusSession.ts:43-52`。
- 接口面板读取失败用默认值覆盖配置：`HttpPanelView.vue:435-445`。
- 自绘对话框：`StorageSettings.vue:151`、`ImageCropDialog.vue:101`、`TimetableEditor.vue:121`、`FilePreviewDialog.vue:130`、`PptCaptureView.vue:1365`。
- 调试面板硬编码 `api.xjtu-launcher.cn` 与 `lms.xjtu.edu.cn`：`features/plugins/openapi.ts:3`、`HttpPanelView.vue:33,126-177`。

## 低优先级

- 校园页自建 `.cv-btn`（86 处）与 `cv-select`，需按设计审批流程迁移。
- 固定颜色值：`CommunityView.vue:798`、`SeatMap.vue:89`、`CampusLoginForm.vue:583` 等。
- `agent/expose.rs:144-152` accept 循环无退避；`agent/chat.rs:909-961`、`agent/mcp.rs:562-577` 无长度上限。
- `campusLogin.ts:42-70` 二维码轮询无上限。
- `plugins/cn.xjtu.team-work/plugin.json` 仍写「接口尚未上线，显示示例数据」。
- `core/vault.rs:170` 旧凭据迁移依赖用户重启授权，需在 UI 中说明。

## 修复顺序建议

1. 登录态收口（第 1、2 节的读取命令与 `community_ensure_token()`）
2. 错误原因透传（`network::json`、管理员命令、Team Work 存储）
3. 假成功与配置覆盖（PptCapture、HttpPanel）
4. 组件迁移（对话框 → `SettingsDialog`/`UiDialog`，校园按钮 → `UiButton`）
5. 资源上限与轮询退避
