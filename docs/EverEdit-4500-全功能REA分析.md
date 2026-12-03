# EverEdit 4500 全功能 REA 深度分析报告

> 分析目标：`everedit_win64_4500_setup.exe`（5,224,218 B）  
> 遵循规范：REA Evidence Discipline（Observation / Inference / Unknowns 严格分离）

---

## 1. 版本与架构总览（First Look）

- **[Observation `E-4500-01`]** `everedit_win64_4500_setup.exe` 解包后核心二进制与 `everedit-ref` 字节级一致（SHA-256 前 16 位完全相同）：
  - `EverEdit.exe`：`4,372,480 B`（`280ea6e46c50a825`），主程序框架、命令调度、菜单/停靠窗格、脚本宿主与授权校验。
  - `textedit.dll`：`516,096 B`（`c29560c04b4806a2`），无加壳 x64 核心文本编辑控件（导入 `IMM32` / `gdiplus` / `ole32!RegisterDragDrop`）。
  - `hexedit.dll`：`189,472 B`（`ba544c4dc4dcce32`），十六进制编辑器组件。
  - `shelltree.dll`：`210,976 B`（`b916852e397c8bf9`），文件树/工程侧栏组件。
  - `chardet.dll`：`179,744 B`（`1f3db7977b6f4730`），多语言编码自动探测。
  - 辅助可执行与插件：`eeie.exe`、`assoc.exe`（文件关联）、`update.exe`、`uac.exe`、`sqlite3.dll`、`libcurl.dll`、`plugin/AutoTag.dll`、`bin/{ctags.exe, diff.exe, sort.exe}`。
- **[Observation `E-4500-02`]** 主界面与功能面全量规模：
  - **54 组菜单**（主菜单 `MENU128` 含 **358** 项）；
  - **87 个对话框**（`DLG202`..`DLG307`）；
  - **343 条唯一 `cm_*` 命令**（分属 **24 个功能域**）；
  - **74 份语法规则**（`.mac` + `.kwd`）、**24 套主题**（`.ini`）、**61 个语言包**（`package/*.pkg`）、**16 个代码片段库**（`.snippet`）、**14 个调用提示库**（`.ecp`）、**5 套 `.esm` 编辑模式**（CSS/HTML/JS/Markdown/Everedit）与 **4 个新建模板**。

---

## 2. EverEdit 4500 全功能矩阵（24 大功能域 · 343 条 `cm_*` 命令）

### 2.1 文件与会话管理（`file` 22 + `new` 1 = 23 条）
- **新建与模板**：普通文本、二进制（`cm_hex_new`）、配置模板、其它文件类型（`template/`）。
- **打开与重读**：打开文件、打开文件夹内文件、重新读取（`cm_file_reload`）、指定编码重读（`cm_file_reloadwithencoding`）、恢复最后关闭的文件（`cm_file_open_recently_closed`）、打开所在文件夹、新建实例。
- **保存与关闭**：保存、全部保存、另存为、另存为脚本、关闭、关闭其它窗口、关闭全部窗口、关闭左侧窗口、关闭右侧窗口。
- **会话与历史**：保存到新会话、保存到当前会话、清除会话菜单、最近的文件、清除历史记录。
- **打印**：打印、打印预览。

### 2.2 文本编辑与行操作（`edit` 46 + `delete` 12 + `insert` 5 = 63 条）
- **基础与撤销**：撤销、重做、覆盖/插入切换（OVR/INS）、禁止编辑只读锁（`cm_doc_donotallowedit`）。
- **剪切/复制/粘贴增强**：剪切并追加、复制并追加、复制当前行、复制为 RTF（带语法着色）、原始复制、复制路径/文件名、粘贴到列模式（`cm_edit_pastecolumn`）、粘贴到行尾（`cm_edit_pastetail`）、带缩进粘贴（`cm_edit_pasteindent`）、从剪贴板历史粘贴、清空剪贴板、剪切/复制已标记行。
- **行与空白处理**：复制当前行、复制选区、删除行、删除空行、删除重复行、删除行首空白、删除行尾空白、删除至行首/行尾、删除前/后单词、合并行（`cm_edit_joinlines`）、交换字符（`cm_edit_transpose`）。
- **缩进、对齐与排版**：增加/减少缩进、格式化缩进（`cm_edit_formatindent`）、Tab↔空格互转（全局与仅行首）、软 Tab、左/中/右对齐。
- **大小写与全半角**：全大写、全小写、首字母大写（Capitalize）、大小写反转、全角↔半角互转。
- **注释与插入**：行注释/取消行注释、块注释/取消块注释、插入日期/时间、前/后插入空行、插入颜文字（`cm_emoji_*`）。

### 2.3 选择、多光标与列模式（`select` 30 + `move` 31 + `goto` 2 = 63 条）
- **选区操作**：全选、选择当前行、选择当前单词、快速选择下一处相同词（`cm_select_quick`）、添加全部匹配为多光标（`cm_select_addall`）、选区拆分为多行光标（`cm_select_splitintolines`）、恢复选区、锚点选择。
- **列/矩形块选择**：上/下/左/右列选择（`cm_select_col*`）、列编辑模式切换（`cm_view_colmode` / `cm_doc_vertmode`）。
- **智能导航**：匹配括号跳转与选中到括号（`cm_move_brace` / `cm_select_topair*`）、跳出成对符号（`cm_move_jumpoutofpair`）、上/下编辑位置跳转、上/下光标历史跳转、按段落/子行/单词移动。
- **极速跳转**：Goto Anything（`cm_goto_anything`）、跳转到符号（`cm_goto_symbol`）、转到行（`cm_move_goto`）。

### 2.4 查找、替换与多文件搜索（`find` 8 + `replace` 2 = 10 条）
- 查找 / 替换独立对话框、迷你/增量查找栏（`cm_find_mini`）。
- 查找全部（结果面板）、查找下一个/上一个、查找当前词下一个/上一个。
- **在文件中查找和替换**（`cm_find_infiles`，目录递归 + 过滤）、**批量替换**（`cm_replace_batch`）。
- 支持正则、区分大小写、全词、选区、转义序列与反向引用。

### 2.5 语法高亮、编码、自动完成与代码折叠（`doc` 21 + `folding` 15 + `highlight` 4 = 40 条）
- **语法引擎**：`.mac` + `.kwd` 规则树（67 独立语法 + 7 片段），支持多语言嵌套（如 HTML 内嵌 JS/CSS/PHP）。
- **自动辅助**：自动完成（`cm_doc_autocomplete`）、自动缩进、自动配对括号引号、调用提示（`calltip/*.ecp`）、代码片段（`snippet/*.snippet`）、拼写检查（`cm_spell_*`）。
- **编码引擎**：UTF-8 / UTF-8 BOM / GBK / UTF-16 LE/BE / 其它编码探测（`chardet.dll`）、单文件与批量转码（`cm_doc_convertencoding_multiple`）。
- **代码折叠**：按语法或缩进折叠、折叠/展开全部、折叠/展开当前层级、折叠至 2~9 级。
- **辅助高亮**：匹配括号高亮、当前选中词全篇高亮（`cm_highlight_sel`）、颜色代码高亮（`cm_highlight_color`）、URL/Email 高亮（`cm_highlight_urlemail`）、8 色自定义标记（`cm_misc_usermarker_1..8`）。

### 2.6 视图、窗口、换行与停靠面板（`view` 34 + `window` 22 + `wrap` 8 + `dock` 9 = 73 条）
- **9 大停靠面板（Dock）**：文件管理器（`shelltree.dll`）、目录视图、大纲视图（Outline）、打开的文件、收藏夹、代码片段、书签管理器、命令行窗口、输出面板。
- **编辑器视觉开关**：行号、折叠边栏、缩进参考线、空白符/控制字符/换行符/EOF 显示、标尺、列标记线、边界线、当前行高亮、行间距、5 套自定义字体与缩放、状态栏/工具栏/标签栏/模式栏切换、全屏、专注模式（`cm_doc_focusmode`）。
- **窗口与分屏**：水平/垂直分屏、克隆当前文档到新窗口、多标签分组与合并、同步滚动、窗口置顶、窗口透明度（10%~80% 及自定义）、内置浏览器预览（`cm_view_webpreview*`）。
- **换行模式**：取消换行、按窗口边缘、按固定列数、按像素宽度、智能换行、子行缩进。

### 2.7 工程、工具、宏、插件与内置辅助（`tool` 20 + `base64` 4 + `macro` 6 + `addon` 2 + `ftp` 1 + `hex` 1 = 34 条）
- **十六进制编辑器**：`hexedit.dll` 提供二进制/HEX 查看与编辑（`cm_hex_new` / `cm_edit_hexmode`）。
- **内置实用工具**：文件比较（集成 `diff.exe`）、排序与升/降序（`sort.exe`）、选区数字求和（`cm_tool_sumsel`）、行序列号生成（`cm_tool_sequence`）、颜色拾取器（`cm_tool_colorpicker`）、AES/文本加解密（`cm_tool_encrypt` / `cm_tool_decrypt`）、Base64 UTF-8/多编码编解码、文本统计（字数/行数/字符数）。
- **外部工具与扩展**：9 个可配置外部工具槽（`cm_tool_tool1..9`）、`ctags.exe` 符号索引、FTP 管理器（`cm_ftp_manager`）、剪贴板监视器。
- **宏与脚本系统**：VBScript 宏录制/回放/重复/编辑/另存为、`.esm` 模式脚本（`mode/`）、事件钩子（`cm_event_*`）、插件与扩展管理器（`plugin/AutoTag.dll` + `addon`）。

---

## 3. 与当前 MiniEdit 2.0.2（纯原生版）对照及复用边界

| 能力模块 | EverEdit 4500 | MiniEdit 2.0.2 现状 | 后续移植建议（原生 Rust 路线） |
|---|---|---|---|
| 语法高亮 & 主题 | 67 语法 + 24 主题 | **已完整对齐**（纯 Rust 解释器） | 保持现有引擎，补充 URL/颜色/选中词高亮 |
| 代码折叠 | 按语法/缩进 + 2~9 级 | **已支持基础折叠/全部折叠/展开** | 补全按层级折叠（`level2..9`） |
| 多标签 & 原生菜单 | 54 组菜单 / 358 项 | **已支持原生 8 主菜单 + 标签页** | 按 `cm_*` 逐步扩充菜单与快捷键绑定 |
| 文本编辑内核 | 多光标 / 列选择 / 全部 `edit`+`delete` | **单光标 / 选区 / 撤销 / 基础行操作** | 补全剩余纯文本命令（排序/去重/求和/序号/注释/对齐/Tab空格互转），再加多光标/列模式 |
| 查找替换 | 单文件 / 全部结果 / 文件夹内查找 / 正则 | **基础查找与单文件替换** | 优先补齐：正则查找、文件夹内查找 (`cm_find_infiles`)、查找结果面板 |
| 停靠侧栏 | 文件树 / 大纲 / 书签 / 打开文件等 9 个 | 未实现 | 用 Win32 TreeView/ListView 原生补齐文件树、打开文件列表与大纲 |
| 十六进制视图 | `hexedit.dll` | 拒绝二进制并提示 | 可在 Rust 内直接实现轻量只读/编辑 Hex 视图 |
| 宏 / 32位64位插件 / 联网升级 | VBS 宏 / DLL 插件 / FTP / 激活 | 不复刻授权与联网更新，宏可用脚本替代 | 保持纯离线、轻量化（< 2MB）优势 |

---

## 4. 残余未知项（Unknowns）
1. `textedit.dll` 与 `hexedit.dll` 导出表为空（非标准 C 导出名），推测通过 COM/虚表接口或私有导出约定与 `EverEdit.exe` 交互（未做动态调试确认）。
2. `EverEdit.exe` 内 22 处 `.vmp0` 跳转桩的具体指令语义未反编译（高概率为授权验证）。
