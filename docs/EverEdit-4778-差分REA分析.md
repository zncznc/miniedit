# EverEdit 4778 差分 REA 深度分析报告

> 对比基线：`D:\REA\everedit-ref`（4500） vs `everedit_win64_4778_setup.exe`（已解包至 `D:\.temp\everedit-4778`）  
> 遵循规范：REA Evidence Discipline（Observation / Inference / Unknowns 严格分离）

---

## 1. Evidence 索引与安装包概况（First Look）

- **[Observation `ev_025c23354fae67b634f59ec242ede9f41e97981c4accb02fcbf9c391a58ebb9f`]** `inspect_artifact`：安装包 SHA-256 为 `a7674c5147407de8a894e5c77bd8085a5dfa8c64f7837933693077e540929df1`，PE32 外壳。
- **[Observation `ev_b571c9ae51c01c5d46dc3254a8ec0a2aebe81d92471e525decc079e8b348a250`]** `inspect_pe_overlay`：文件大小 `10,681,305 B`，在偏移 `60416` 处存在 NSIS-2 LZMA overlay（`10,620,889 B`）；解包后共 350 个文件（`32,068,379 B`）。
- **[Observation `ev_22544fca1a61d18ed75359add4325490f669f2b90f4ff7de93f31f57d0cd89fc`]** `compare_artifacts`（4500 vs 4778）：
  - `unchanged`: **226**
  - `added`: **39**（核心新增：`gitpanel.dll`、`ftp2.dll`、`WebView2Loader.dll`、`uchardet.dll`、`libssl-3-x64.dll`、`libcrypto-3-x64.dll`、`libssh2.dll`、`mode/JSON.esm`、`mode/json/*.ejs`、`mode/markdown/format_table.ejs`、`mode/markdown/task_impl.ejs`、`syntax/json.mac`、`theme/EverEdit_Dark.ini`、`theme/Markdown_Dark.ini` 等）
  - `removed`: **22**（移除 `assoc.exe`、`bin/diff.exe`、`chardet.dll`、`eeie.exe`、`image/emoji.*`、`lang/1041.lng`、`cm_config_assoc`、`cm_emoji_*` 等）
  - `changed`: **110**（`EverEdit.exe` `4,372,480 -> 6,624,256 B`、`textedit.dll` `516,096 -> 582,144 B`、`hexedit.dll` `189,472 -> 244,736 B`、`shelltree.dll` `210,976 -> 266,240 B`、`syntax/markdown.mac` `3,393 -> 5,135 B`、`lang/2052.lng` 新增 221 条词条等）
- **[Observation `ev_d2e091eca7060fe286d4640c0b5944d3e84103e3c574df510a40221eb13f956a`]** `inspect_pe_imports` (`gitpanel.dll`)：x64 PE（`390,144 B`），导入 9 个 DLL、246 个函数；字符串显示其通过 `git.exe`（`--porcelain`、`--branch`、`--name-status`、`GIT_TERMINAL_PROMPT`、`GIT_ASKPASS`）驱动状态、暂存、提交、分支、Stash、Diff、日志与 `.gitignore` 操作。
- **[Observation `ev_1ed9ad70a8f44075ff74c39dd9a614fe8e8b07b91b225182b57a556cb4d2a009`]** `inspect_pe_resources` (`gitpanel.dll`)：包含 16 项资源（含 2 组菜单、3 个对话框、4 组字符串表）。
- **[Observation `ev_aa59a548eb5c8a4619fadff45e4d05df583f3fd1455dcba28dc569a2c1452338`]** `inspect_pe_imports` (`textedit.dll`)：x64 PE（`582,144 B`），较 4500 新增导入 `DWrite.dll`，与 `[DLG275]` DirectWrite 渲染与深色主题灰度平滑设置相吻合。

---

## 2. 4778 核心新功能与 MiniEdit 2.1.11 复刻对照

| 4778 新功能 / 变更 | 来源锚点（资源 / 二进制） | MiniEdit 2.1.11 复刻方案 |
|---|---|---|
| Git 侧栏面板 | `gitpanel.dll`、`[DLG700]`、`[MENU128] 1489` | 原生 Rust `native/src/git.rs` + 侧栏第 6 标签 `Git` + 右键菜单（打开/Diff/暂存/取消暂存/丢弃/加 `.gitignore`/提交/拉取/推送/刷新），`CREATE_NO_WINDOW` 防黑框 |
| Git 合并冲突解决器 | `[DLG310]`、`[STRING] 16126..16135` | `git::scan_conflicts` / `resolve_conflict` / `resolve_all_conflicts`，菜单支持跳转下一冲突、采用当前/传入/两者/都不要、全部采用当前/传入 |
| JSON 工具模式与语法 | `mode/JSON.esm`、`mode/json/*.ejs`、`syntax/json.mac` | 同步 `syntax/json.mac`；在 `tools.rs` 新增 JSONC 注释剥离、格式化、压缩、键排序格式化、精准行列校验、转义与反转义 |
| Markdown GFM 增强 | `syntax/markdown.mac`、`format_table.ejs`、`task_impl.ejs` | 同步新版 `syntax/markdown.mac`（GFM 表格/删除线/图片/自动链接/任务清单/`~~~`）；在 `tools.rs` 新增中英文宽字符表格对齐、插入表格骨架、任务清单切换与标题切换 |
| 深色主题与一键切换 | `theme/EverEdit_Dark.ini`、`theme/Markdown_Dark.ini`、`[MENU128] 1711` | 同步为 `MiniEdit_Dark.ini` 与 `Markdown_Dark.ini`，支持 `Ctrl+Alt+D` 即时互切深/浅主题并记忆到 `state.json`（UI 层屏蔽旧品牌名） |
| DirectWrite 灰度平滑 | `textedit.dll` (`DWrite.dll`)、`[DLG275] 1212/1213` | 深色主题下支持 `D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`（默认开启，可切换），消除彩色边缘 |
| 增强型行内 Diff 比较 | `[DLG266] 3006..3009`、`[STRING] 16103..16112` | `diff.rs` 新增 `DiffOptions`、`diff_lines_with_options`（忽略大小写/行尾空白/全部空白/空行、行内前后缀差异及超大文件降级提示） |
| 搜索缓存目录与二进制过滤 | `[MENU368] 1/2` | `dock.rs` 统一 `is_ignored_dir` 过滤 `.git/.svn/.hg/node_modules/__pycache__/.venv/venv/target/dist/build/out/.next/.cache/.idea/.vscode/obj/vendor`，并在读取前跳过常见二进制扩展名 |
| 指定编码加载 | `[MENU128] 1658`、`[DLG269] 1215` | 文件菜单新增「指定编码加载」子菜单（UTF-8 / GBK / UTF-16 LE / UTF-16 BE），不修改磁盘即可按指定编码重读当前文件 |
| 内部 Bug 修复 | MiniEdit 源码排查 | 修复右侧垂直滚动条误嵌套在 `dock_w > 0` 内导致默认不显示、自动换行下点击折叠边栏错行、停靠栏/底部面板滚轮失效、默认主题指向不存在的 `Default.ini` |

### 明确不复刻边界
- `ftp2.dll` / `libssh2.dll` / `libssl-3-x64.dll`（远程 FTP/SFTP 客户端，超出离线轻量编辑器边界且会大幅膨胀体积）。
- `[DLG309]` 付费授权弹窗、`update.exe` 联网自动更新、`WebView2Loader.dll` 浏览器预览引擎。

---

## 3. 推断（Inference）与残余未知项（Unknowns）
- **[Inference]** `textedit.dll` 新增导入 `DWrite.dll` 且 `[DLG275]` 增加 DirectWrite 灰度平滑选项，说明 4778 主要通过切换 DirectWrite 渲染管道改进深色主题及高 DPI 字体清晰度。
- **[Unknowns]** `gitpanel.dll`、`textedit.dll` 与 `EverEdit.exe` 内部函数未做完整反编译/动态调试，所有 Git 操作语义均基于字符串锚点、菜单/对话框资源与标准 `git` CLI 协议推断并以 MiniEdit 原生代码独立实现。
- **[Unknowns]** `EverEdit.exe` 的会话临时恢复目录异常提示（`[STRING] 15173..15176`）的具体触发时机未通过动态运行验证。
