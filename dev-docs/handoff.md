# 桌面端当前交接

先看[项目首页](../README.md)的开发版本，核对 `git status -sb` 和 `git branch -a`。提交、构建和发布按[开发者手册](../dev-tools/README.md)执行，项目约束见[约定手册](CONVENTIONS.md)。

## 当前决策

- 日常工作汇入 `dev`。已有功能分支继续保留，合入前核对与最新 `dev` 的差异。应用发版只走同仓 `dev` → `main` PR。
- 0.9.3 的图书馆选座移植仍需评审临时排布。新设计须取得明确同意后再实现。开发版本与已发布安装包分别核对。
- 自动测试、真实账号或真机验证、用户验收分开记录。首次按新流程发版时复核实测 SHA、Owner 审批、签名包和镜像。

## 接手任务

| 要做什么 | 从哪里开始 |
| --- | --- |
| 查看剩余开发工作、确认需求背景 | [待办](../todo_list.md) · [需求时间线](planning/need-do.md) |
| 确认验证范围和未验收项 | [验收清单](../acceptance_list.md) · [版本记录](../docs/releases/README.md) |
| 查开发步骤、代码边界与历史 | [操作指南](guides/README.md) · [技术参考](reference/README.md) · [历史归档](archive/README.md) |
