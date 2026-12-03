# MiniEdit Agent-Driven GUI Bridge

按 [agent驱动GUI协议-规格.md](file:///d:/REA/agent驱动GUI协议-规格.md) 实现的最小可运行协议原型，可直接对接任何 MCP 客户端。

## 文件结构

- [host_bridge.py](file:///d:/REA/miniedit/agent-bridge/host_bridge.py) — 宿主侧状态引擎与 JSON-line 本地 Socket 服务（实现 4 类 8 个工具、项目层撤销历史、`.patched` 副本补丁与 6 行按动词分档权限表）。
- [mcp_server.py](file:///d:/REA/miniedit/agent-bridge/mcp_server.py) — 无状态 STDIO MCP Server，由宿主注入 `MINIEDIT_BRIDGE` / `MINIEDIT_AGENT` / `MINIEDIT_CHAT` 环境变量后启动。
- [test_acceptance.py](file:///d:/REA/miniedit/agent-bridge/test_acceptance.py) — 端到端验收测试（覆盖规格 §8 全部 5 条判据）。

## 运行验收测试

```powershell
python d:\REA\miniedit\agent-bridge\test_acceptance.py
```

## 与 MiniEdit 宿主界面对接映射

| 协议工具 | MiniEdit 前端/宿主挂钩（`js/app.js` / `window.__mini`） |
|---|---|
| `current_view` | 读取 `state.tabs[state.active]`、光标行列、`state.themeName`、`state.wrap`、`state.zoom` |
| `open_target` | 调用 `activate(i)` + `gotoLine(line)` |
| `set_view` | 调用 `applyTheme(theme)` / `setTabSyntax(syntax)` / `applyZoom()` |
| `rename` / `annotate` | 写入项目层侧栏状态与可撤销历史（不改动磁盘原文件） |
| `propose_patch` | 推入待审卡片；用户点击“接受”后仅写 `<原文件名>.patched` |
