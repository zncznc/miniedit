# AGENTS.md — MiniEdit

给接手本仓库的 AI 代理（Antigravity）的工作约定。动代码前先读完这一页。

## 这是什么

Windows 桌面代码编辑器（Electron + 原生 JS 编辑器内核 + Rust/WebView2 外壳）。
**高亮规则不写在程序里**——直接解释 EverEdit 分发格式的 `syntax/*.mac` 与 `theme/*.ini`，
所以"像不像"可以逐条数出来。当前版本 2.1.8。

## 路径与运行

- 仓库：`D:\REA\miniedit`
- 开发：`npm start`（electron .）
- 校验：`npm run verify`
- 打安装包：`npm run dist`（electron-builder / NSIS）；外壳单独构建：`npm run dist:shell`（`shell/build.sh`）
- 已知专用测试：`npm run test:fold`（折行）、`npm run unsupported`

## 硬约束

- 语言：中文注释与文档，标识符英文。
- 改完必须跑 `npm run verify`（以及相关的 `test:fold`），不能只改不验。
- `dist*/`、`node_modules/`、`build/` 里的产物不进仓库。
- 窗口必须是 GUI 子系统（不能在启动时弹黑框），`shell/build.sh` 会校验 PE 头，别绕过。

## 工作区状态（2026-12-03 交接时）

**有未提交改动，属于正在进行中的功能**，不是脏数据：

- 修改：`.gitignore` `README.md` `desktop/main.cjs` `js/app.js` `js/commands.mjs` `js/menu.mjs`
  `package.json` `shell/{Cargo.toml,Cargo.lock,build.sh,installer.nsi}` `shell/src/main.rs` `tools/cmd-test.mjs`
- 新增（未跟踪）：`agent-bridge/`、`native/`、`assets/reference/calltip/`、`assets/reference/snippet/`、
  `docs/EverEdit-4500-全功能REA分析.md`

接手时先 `git status` 看清楚，再决定是继续做还是先提交一个 WIP；**不要直接丢弃这些改动**。

## 最近的提交（上下文）

```
ad813f6 修「MiniEdit 里是旧内容、记事本里是新内容」：恢复快照先跟磁盘对账
de3c407 1.5.0：命令层 + 菜单栏，74/131 条 EverEdit 命令；修安装后要求重启
64e265b 修掉每次启动弹黑框：声明 GUI 子系统，构建时校验 PE 头
```

## 参考材料

- `docs/` 下有 EverEdit 的 REA 对照分析（`docs/EverEdit-4500-全功能REA分析.md` 等），是"该实现哪些命令/行为"的依据。
- 同目录 `everedit-ref/`（`D:\REA\everedit-ref`）是参考安装体，不要改动、不要提交进本仓库。
