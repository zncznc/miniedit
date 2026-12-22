# MiniEdit 2.3.0

一个能装进 Windows 的代码编辑器。**高亮规则不写在程序里**——它直接解释分发格式的
`syntax/*.mac` 与 `theme/*.ini`，所以"像不像"可以逐条数出来，不用靠肉眼比。

> **2.3.0 更新**：全面消灭“半成品”单行栏——1:1 复刻原生 Win32 **浮动非模态「查找 / 替换」对话框**（历史下拉、自动填入选中词、区分大小写/全字/正则/扩展 `\n,\t`/循环查找/继续到下一文件/查到即关/高亮匹配/增量查找/查找全部/`替换>>` 即时展开及当前文件/选区/全部打开文件范围）、**「在文件中查找和替换」对话框**（排除目录/反向匹配/仅路径/`.bak` 备份）、**「高级排序」**（字母/数字/行长度）、**「插入序列」**（10/16进制/列插入/实时预览）、**「跳转行 / 字节偏移」**、**「批量转码・换行符」**、**「取色器」**，并补全选择整行、删词、缩进粘贴、复制/剪切书签行、光标/编辑位置导航（`Alt+Left/Right`）与 `Ctrl+F3` 找单词。
>
> **2.2.2 更新**：精准修复选区配色与全篇同词高亮——恢复主题深蓝 `#000080` 选区背景并应用 `sel_fg` 纯白文字，修正绘制层次确保选区压在所有高亮块之上；选中单行文本后全篇自动亮起鲜明 `#FFFF80` 圆角边框高亮（跳过选区自身）；支持 Markdown 粗体内部嵌套 `` `代码` `` 透出绿色高亮、当前行与橙色高亮块柔和浅青融合、自动换行续行装订线小圆点 `·`。
>
> **2.2.1 更新**：全面重绘 **41 枚纯 Direct2D 原生多色矢量图标**（零外部资源、支持高 DPI 与深浅主题），新增 **29 按钮 Markdown 专属第二行格式工具栏**（B/I/U、H1–H6、链接、图片、分割线、代码、无序/有序/任务清单、引用、TOC、表格、内置分屏实时预览与导出 HTML）、**原生「设置 / 首选项」对话框**、**打印/打印预览**、**垂直+水平双滚动条**、**单文件自动隐藏标签栏**与 **Alt+拖拽列块编辑**；修复主题 Token 独立背景色/下划线丢失、GFM 表格零宽退栈失败、列表项行内粗体/代码不高亮及 `FoldAnyText` Markdown 标题折叠未生效等核心 Bug；重构清爽左对齐开始页并彻底修复工具条悬停粘滞与光标显示。
>
> **2.2.0 更新**：全面对齐新版 4778 界面 UI 与核心功能——新增 **26 按钮主工具条**（含悬停提示与激活态边框）、**横向列标尺**（1/5/10 刻度与光标列线）、**右侧代码缩略图 (MiniMap)**（支持点击/拖拽滚动）、**水平/垂直分屏视图**、**交互式分区状态栏**（点击切换 `INS/OVR`、`CRLF/LF`、编码、语法、深浅主题、字号，显示冲突数与录宏状态）、**开始页**、**7 标签侧栏（新增收藏夹）**、**底部双模式面板（搜索结果/输出窗口）**、**10 大主菜单**（含动态最近文件、6 种新建模板、会话保存/恢复、外部浏览器预览）、**宏录制/回放/重复**、**8 色自定义标记高亮**、**代码自动补全弹窗 (`Ctrl+Space`)**、**URL/Email 下划线与 `Ctrl+点击` 打开**、**装订线行修改状态条**（橙色未保存/绿色已保存）、**自动配对括号/引号**、**覆写模式 (`Insert`)**、**标签中键/双击关闭** 与 **阅览模式**。
>
> **2.1.11 更新**：基于新款 4778 版本的 REA 差分逆向复刻高价值新功能并修复 5 处缺陷——新增 **Git 停靠面板**（状态分组、暂存/取消暂存/丢弃/Diff/提交/拉取/推送/加入 `.gitignore`）、**Git 合并冲突解决器**（扫描与 4 策略解决）、**JSON/JSONC 工具集**（格式化/压缩/键排序/精准校验/转义）与 `json.mac` 语法、新版 **Markdown GFM 语法与工具**（中英文宽字符表格对齐/插入表格/任务清单/标题切换）、**2 套深色主题**与 `Ctrl+Alt+D` 即时深浅切换、深色主题 **DirectWrite 灰度平滑**、**增强型行内 Diff**、**指定编码加载**与缓存/二进制搜索过滤；同时修复侧栏隐藏时右侧垂直滚动条不显示、自动换行下点击折叠错行、侧栏/结果面板滚轮失效及默认主题名问题。
>
> **2.1.10 更新**：修复新建文档保存时缺少“保存类型”筛选器导致生成无扩展名文件的问题，保存对话框新增常用语言与文本文件类型筛选、默认 `.txt` 扩展名，并在保存后按扩展名自动匹配语法高亮。
>
> **2.1.9 更新**：新增界面对选中文字的状态栏统计提示（`已选 N 字符 / M 行`）与鼠标右键上下文菜单（编辑区右键含撤销/剪切/复制/粘贴/删除选中及「选中文字操作」子菜单，右键点击选区内自动保留选区；标签栏右键支持关闭、克隆与路径操作）。
>
> **2.1.8 更新**：启动编辑器未指定文件时不再自动打开示例文件，直接新建空白文档（`未命名 1`）。
>
> **2.1.7 更新**：新增编辑器右侧可拖拽/点击的原生垂直滚动条，并在查找栏与菜单补齐“查找上一个”（`Shift+F3` / `上一个` 按钮）。
>
> **2.1.6 更新**：修复自动换行模式下 `CreateTextLayout` 最大高度受单行限制导致第二行及后续折行被裁剪的问题，并统一多行折行行距。
>
> **2.1.5 更新**：修复 4 项界面与交互问题——标签标题单行省略号截断（不再折行露半截）、浅/深色主题选区背景高对比度适配、支持默认自动换行（`Alt+Z` 切换）与编辑区悬停切换工字光标（`IDC_IBEAM`）。
>
> **2.1.4 更新**：基于 REA 深度对照分析补齐最后一批高价值原生特性——新增全选所有匹配加多光标（`Ctrl+Shift+D`）、选中词全篇实时高亮、空白符（空格点 `·` / Tab `→` / 行尾 `↵`）可视化渲染、80 列参考线、保序删除重复行、`Ctrl+Backspace`/`Ctrl+Delete` 删词、`Ctrl+Enter`/`Ctrl+Shift+Enter` 上下插空行、`Ctrl+T` 交换字符、左/中/右文本对齐、粘贴到行尾、窗口透明度调节及剪贴板监视器。
>
> **2.1.3 更新**：新增 16 套语言代码片段（`.snippet`，支持侧栏点击与 `Tab` 简写展开）、14 套函数调用提示（`.ecp`，状态栏实时提示签名）、空白符可视化渲染（空格点/Tab 箭头）及选区文本加解密。
>
> **2.1.2 更新**：新增停靠侧栏（文件管理器 / 打开的文件 / 大纲 / 书签管理，`Ctrl+B`）、文件夹内查找（`Ctrl+Shift+F`）与底部结果面板、Goto Anything（`Ctrl+P`）、多光标与拆分为多行光标（`Ctrl+Alt+↑/↓`、`Ctrl+Shift+L`）、十六进制（HEX）视图（二进制文件自动以 HEX 打开）、内置文件差异对比（Diff）、克隆标签及窗口置顶。
>
> **2.1.0 更新**：全面扩展原生编辑器功能——新增恢复刚关闭标签（`Ctrl+Shift+T`）、关闭左侧/右侧/其它标签、全部保存、复制路径/文件名、行上下移动（`Alt+↑/↓`）、缩进/反缩进、行注释/块注释（`Ctrl+/`、`Ctrl+Shift+/`）、首字母大写/反转大小写/全半角转换、删空行/首尾空白、Tab↔空格、匹配括号实时高亮与跳转/跳出（`Ctrl+]`、`Ctrl+\``）、书签系统（`Ctrl+F2`/`F2`/`Shift+F2`）、正则查找替换（支持 `\1` 反向引用）、转到行（`Ctrl+G`）、排序去重（`F9`）、选区数字求和、行序号生成、Base64 编解码、文档统计、缩进参考线、专注模式（`Ctrl+K`）与全屏（`F11`）。
>
> **2.0.2 更新**：精确测量标签页标题宽度并分离绘制关闭按钮 `×` 与分隔线，修复标签关闭按钮视觉位置与点击热区错位的问题。
>
> **2.0.1 更新**：修复 NSIS 安装脚本编码缺少 UTF-8 BOM 导致的安装界面中文乱码（“启动 MiniEdit”），并移除软件内产品名称外部引用。
>
> **2.0.0 更新**：架构升级为 **纯原生 Win32 + Direct2D/DirectWrite**（`native/`），彻底移除 WebView2/Chromium 依赖。安装包回到 **约 1.5 MB**，Windows 10/11 纯内网断网环境免任何运行时直接运行；带来原生 Win32 菜单栏、DirectWrite 高清文本与精准中英文混排光标/IME 定位、67 套 `.mac` 语法高亮与 24 套 `.ini` 主题、代码折叠及查找替换。
>
> **1.6.2 更新**：安装包内置微软官方 WebView2 Evergreen x64 离线运行时（`MicrosoftEdgeWebView2RuntimeInstallerX64.exe`），Win10 纯内网/断网环境安装时无需联网即可自动补齐 WebView2 依赖。
>
> **1.6.1 更新**：修复 Windows 10 启动闪退问题——启动前自动创建 WebView2 数据目录、捕获异常并写 `crash.log` 弹出中文提示，NSIS 安装包内置微软官方 WebView2 引导程序并在缺失时自动静默安装依赖。
>
> **1.6.0 更新**：新增 EverEdit P0 高频命令（恢复刚关闭标签 `Ctrl+Shift+T`、关闭左侧/右侧标签、复制路径/文件名、首字母大写、删行首空白/删至行首行尾、跳出括号 `Ctrl+\``、选区数字求和、行序号生成、插入时间、专注模式 `Ctrl+K Ctrl+F`、清除全部书签，并补齐标准 `cm_*` ID），同步内置 Agent 驱动 GUI 协议桥（[agent-bridge/README.md](agent-bridge/README.md)）。

![MiniEdit 界面](build/screenshot.png)

## 装与用

到 [Releases](../../releases/latest) 下载 `miniedit_2.3.0_setup.exe`，双击安装，可自选目录，装完自动启动。
安装后开始菜单和桌面会有 MiniEdit。第一次启动会打开两个示例文件，直接敲字就能编辑。
工具条是图标按钮，悬停有名称和快捷键提示。

**安装包 868 KB，装完 2.19 MB**——用的是系统自带的 Edge WebView2 渲染界面，不再自带浏览器。
（Win11 自带 WebView2；Win10 装过 Edge 就有。）上一版走 Electron，安装包 108 MB、装完 311 MB，
代码同样是这些，差别全在运行时。两个外壳都在仓库里，见文末「两个外壳」。

| 操作 | 快捷键 |
|---|---|
| 新建 / 打开 / 保存 / 另存为 | `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` |
| 关闭标签 / 切标签 | `Ctrl+W` / `Ctrl+Tab`（`Shift` 反向） |
| 查找 / 替换 / 转到行 | `Ctrl+F` / `Ctrl+H` / `Ctrl+G` |
| 字号 | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` |
| 自动换行 / 全屏 | `Alt+Z` / `F11` |
| 折叠全部 / 展开全部 | `Ctrl+K Ctrl+1` / `Ctrl+K Ctrl+J`（或点行号栏的小三角） |
| 转大写 / 转小写 | `Ctrl+U` / `Ctrl+Shift+U` |
| 删除整行 / 复制当前行 | `Ctrl+L` / `Ctrl+J` |
| 行注释 / 块注释 | `Ctrl+/` / `Ctrl+Shift+/` |
| 缩进 / 反缩进 | `Ctrl+I` / `Ctrl+Shift+I` |
| 上下移动当前行 | `Alt+↑` / `Alt+↓` |
| 排序（升 / 降） | `F9` / `Shift+F9` |
| 选择单词 / 快速选择 | `Alt+W` / `Ctrl+D` |
| 跳到匹配括号 / 选中到括号 | `Ctrl+]` / `Ctrl+Shift+]` |
| 书签 添加 / 跳转 | `Ctrl+F2` / `F2`（`Shift+F2` 反向） |
| 只留一个标签 / 关闭全部 | `Ctrl+Shift+F4` / `Alt+F4` |
| 命令面板 | `Ctrl+P` |
| 切换语言 | `Ctrl+L` 聚焦语言下拉 |

文件也可以直接拖进窗口。最近打开、窗口大小、主题、字号都会记住，存在
`%APPDATA%/MiniEdit/state.json`。

## 命令层

菜单栏有 8 个主菜单（文件 / 编辑 / 选择 / 查看 / 查找 / 工具 / 窗口 / 帮助）。
每个菜单项背后是一条命令，`id` 与快捷键都照 EverEdit 的 `key.ini` 抄，不另起一套：

- `js/commands.mjs` —— 命令注册表。一条命令 = `{ id, 菜单名, 快捷键, 执行 }`，
  文本类命令都是纯函数（`{text,start,end}` 进，`{text,start,end}` 出），能脱离 DOM 单测；
- `js/keys.mjs` —— 按原版写法解析组合键，`Ctrl+K Ctrl+1` 这种两段式也认；
- `js/menu.mjs` —— 菜单树，标签与右栏快捷键都从注册表取，不重复抄写；
- `js/app.js` 里的 `host` —— 命令与编辑器之间唯一的接口（读文档、应用改动、跳转、提示）。

**覆盖率是可数的**：`node tools/ee-audit.mjs` 从原版安装目录里抽出 131 条 `cm_*` 命令，
再数我们注册了几条。现在 **74 / 131 = 56.5%**，剩下的是需要侧栏、十六进制视图、
多光标、宏那些还没做的部分。已实现的每条都有单测：`node tools/cmd-test.mjs` 跑 33 项断言。

撤销栈自己维护（textarea 自带的 undo 在整体替换文本后就断了）：连续输入按 600ms 合并成一步，
每条命令执行前单独压一步，`Ctrl+Z` / `Ctrl+Y` 走这份快照。

## 它凭什么"一样"

三个判断都落在可复核的数据上：

- **语法**：67 个独立语法 + 7 个片段文件，全部来自原版 `syntax/*.mac`；解释器把 67 个全部
  完整解释，未支持语句 0 条，另有 7 处走降级链（PCRE 递归、条件组、宽松量词）做的近似实现。
- **配色**：24 套 `theme/*.ini` 全部可用，每套的 token 颜色由 `const.mac` 的常量表映射生成。
- **行为开关**：`setting.ini` 读到 49 个键，行号、当前行、自动缩进、自动配对、Tab 宽度都按它走。
- **折叠**：52 个语法自带 `FoldText` / `IndentText` / `FoldingMethod` 声明，照声明折；
  其余 21 个按缩进兜底，界面上会标出来源。声明挂在区域上也算数——`php.mac` 的根是 HTML
  解析器（按标签折），PHP 代码的 `{` 规则挂在 `rPhp` 区域，两套规则都会被考虑。
- **外挂词表**：`php.mac` 的关键字不在 `.mac` 里，而在 `php.kwd` 的四段（关键字 / 内置函数 /
  魔术常量，颜色各不同），解释器按 `AddWordFromFile` 真去读这份文件。

## 结构

```
shell/src/main.rs     WebView2 外壳：窗口、自定义协议、IPC 路由、原生对话框
shell/src/bridge.rs   注入页面的 window.miniedit（与 preload.cjs 接口一致）
shell/src/text.rs     编码与行尾（encoding_rs，UTF-16 手工拼 BOM）
shell/src/bundle.rs   assets/reference → /api/bundle 的 JSON
shell/src/state.rs    %APPDATA%/MiniEdit/state.json
shell/installer.nsi   NSIS 安装脚本（约 100 行）
desktop/main.cjs      Electron 主进程：窗口、菜单、文件对话框、编码读写
desktop/preload.cjs   contextBridge，只暴露必要方法（sandbox 打开）
desktop/encoding.cjs  编码识别与写回（GBK 走 iconv-lite，UTF-16 手工拼 BOM）
desktop/reference.cjs 只读参考数据，把 syntax/theme 当配置读
js/core/mac.mjs       .mac 文件解释器（词法 + 中间表示）
js/core/highlight.mjs 逐行分词器（支持跨行区域与捕获组）
js/core/theme.mjs     theme/*.ini → CSS 变量与 token 类
js/core/fold.mjs      折叠区间（配对法 / 缩进法，声明可挂在区域上）
js/app.js             编辑器主体：标签、渲染、查找替换、文件操作、命令宿主
js/commands.mjs       命令注册表（id 与快捷键照 EverEdit key.ini）
js/keys.mjs           组合键解析与分发（支持 Ctrl+K Ctrl+1 两段式）
js/menu.mjs           菜单栏与命令面板
js/guard.js           启动守卫：模块加载失败时把错误显示出来，而不是白屏
assets/reference/     随包分发的 syntax / theme / setting.ini
tools/verify.mjs      覆盖率统计，`npm run verify`
tools/unsupported.mjs 未支持语句按「语句名 × 文件数」排序，`npm run unsupported`
tools/fold-test.mjs   折叠区间的不变量检查，`npm run test:fold`
tools/ee-audit.mjs    从原版安装目录抽菜单/快捷键，算复刻覆盖率，`npm run audit`
tools/cmd-test.mjs    命令层单测（33 项断言），`npm run test:cmd`
tools/crop-png.mjs    裁剪放大截图（只依赖 zlib），查像素细节用
```

两套外壳共用同一份前端；数据在安装目录里只读，用户文件永远在外面读写，互不影响。

## 开发与打包

```bash
# WebView2 外壳（默认，出 868 KB 安装包）
cd shell && ./build.sh          # cargo build --release + makensis
MINIEDIT_WEB=<仓库根> MINIEDIT_SMOKE_SHELL=1 shell/target/release/MiniEdit.exe

# Electron 外壳（备用）
npm install
npm run serve       # 浏览器模式，http://127.0.0.1:5178
npm start           # 桌面模式（需要 electron）
npm run verify      # 打印每个语法文件的解释结果
npm run test:fold   # 折叠区间的不变量检查
npm run test:cmd    # 命令层单测
npm run audit       # 复刻覆盖率：菜单/命令/对话框 对 EverEdit 原版
npm run unsupported # 未支持语句排序（语句名 × 文件数）
npm run dist        # 出安装包 → dist/miniedit_1.6.2_setup.exe
```

安装包不进仓库，只挂在 Releases 上；`dist/`、`dist-shell/` 已在 `.gitignore` 里。

打包机注意三条：

- WebView2 版要 NSIS 3：`winget install NSIS.NSIS`；Rust 用 `windows-gnu` 工具链即可，**不需要 MSVC**
  （wry 的 `WebView2Loader.dll` 从 `target/*/build/webview2-com-sys-*/out/x64/` 拷出来）；
- 环境里有 `ELECTRON_RUN_AS_NODE=1` 时 electron 会被当成纯 Node 跑，启动前要 `env -u ELECTRON_RUN_AS_NODE`；
- 本机 `NODE_OPTIONS` 里注入的 safe-delete shim 会让 electron-builder 清目录时 EPERM，打包要
  `env -u NODE_OPTIONS`。

### 自检

两套外壳各有自己的无头自检。

**WebView2 版**：`MINIEDIT_SMOKE_SHELL=1` 启动，3.5 秒后注入探针，逐步收集（每步单独 try/catch）。
探针会先等启动真的完成（`ready`，最多 15 秒）——全新 WebView2 profile 首次渲染比固定等待慢，
不等就会把"还没启动完"误报成"模块没加载"。

1. `dom`：页面 URL、`#ta` 是否存在、body 长度；
2. `state`：标签、语法数、主题数、高亮行数、图标数；
3. `recover`：预置一份"比磁盘短"的 `recovery.json`，确认打开的是**磁盘上的完整内容**而不是旧快照
   （`tabs=1`、`dirty=0`），另置一份"改过中间"的，确认两份都留（`tabs=2`、旧的那份标 `（上次未保存）`）；
4. `menu`：点开「查看」，确认弹层出来，且**有子菜单的行与普通行的文字左边界对齐**（差 ≤1px）；
5. `cmd`：菜单栏主菜单数量，跑一条命令（复制当前行）确认文本变长，再撤消确认复原；
6. `io`：经 IPC 写 GBK + CRLF 中文，再读回来比对编码 / 行尾 / 正文；
7. `fold`：点第一个三角，确认行数变少、箭头变 `▸`，再触发 `beforeinput` 确认正文复原；
8. `layout`：工具条按钮有没有被折行裁掉、缩进线数量；
9. `boot`：`/api/bundle` 里语法与恢复快照的数量。

结果一次性打印成 `SMOKE_SHELL {...}` + `SMOKE_OK`。安装后的 `D:\MiniEdit` 已用这条链路跑过：
`ready=true` / 9 步全 ok / 8 个主菜单 / 菜单行对齐 `aligned=true`（232 = 232）/ `cmd.grew && cmd.undone` /
67 个语法 / 24 套主题 / 69 行高亮 / `fold.restored=true` / GBK 往返 `same=true`。

**Electron 版**：`MINIEDIT_SMOKE=<png>` 启动，走 IPC 往返、点三角折叠、抓界面状态、量工具条，
最后截一张图退出。窄窗口和缩放也能量：`MINIEDIT_SMOKE_SIZE=720x480`、`MINIEDIT_SMOKE_ZOOM=1.8`。

## 折叠是怎么做的

文本框（`<textarea>`）没法只隐藏其中几行，所以折叠做成**视图层**：`tab.text` 永远是正文，
折叠只决定"把哪几行放进文本框"。有三条约束保证它不会写坏文件：

- **正文只有一个来源**：保存、查找、编码转换全部读 `tab.text`，不读文本框里的内容；
- **一改文本就先展开**：`beforeinput` 与 `keydown` 在插入/删除前调用 `unfoldAll()`，
  光标按"视图偏移 → 真实偏移"映射回去，所以不存在"从折叠视图取正文"的路径；
- **折叠不带脏标记**：折叠/展开不改 `tab.text`，也不置 dirty。

折叠区间优先用语法文件自己的声明（`FoldText` + `UnfoldText` 配对法、`IndentText` /
`FoldingMethod="indent"` 缩进法），没声明才按缩进兜底——这条"来源"在界面上可见，
不是黑箱。

## 从 53 条未支持，到 0 条

先把 53 条按「语句名 × 出现文件数」排序（`node tools/unsupported.mjs`），结果很反直觉：
看着像 53 个坑，其实是 6 个根因，而且大头不是新语法，是**一处失败带崩一片**。

| 根因 | 条数 | 说明 |
|---|---|---|
| 正则写法 JS 的 `RegExp` 不接受 | 7 | PCRE 递归 `(?R)`、条件组 `(?(?=…))`、`\|?` 这种宽松量词、多写一个右括号 |
| 上一行失败带出的级联 | 27 | `Set iX = CreateItem(...)` 失败后，后面每处 `AddItem(iX)` 都报"未定义标识符" |
| VBScript 过程 `Sub AddAutoCaseWord` | 8 | 原版脚本段：`wWord.AutoCase=True` 后重新 `AddWord` |
| 标识符大小写不一致 | 8 | 声明 `rLine20`、调用写 `rline20`——VBScript 本来就不区分大小写 |
| `AddWordFromFile` + `SCRIPT_PATH` 拼路径 | 2 | 关键字表是外挂的 `php.kwd` |
| 语句多写一个右括号 | 1 | 原版宿主容忍，JS 会整条作废 |

处理办法对应六处改动：

- **正则降级链**：原样编译 → 宽松量词按字面量 → 去掉多余右括号 → 递归降为一层 → 条件组降为
  普通分组。每降一级都在报告里留一条"近似理解"，和"不支持"分开记。真正救不回来的正则用
  `(?!)`（永不匹配）占位，规则树结构保持完整。
- **占位不级联**：`CreateItem` / `Set` 求值失败时给一个死节点，后面的 `AddItem` 变成无操作，
  错误数才等于真实缺口数。
- **标识符不区分大小写**：环境变量统一按小写存，这是 VBScript 的语义。
- **脚本过程**：先登记本文件所有 `Sub`/`Function`（nsis 的定义写在调用之后），再执行调用。
- **内置常量与外挂词表**：`SCRIPT_PATH` 指语法目录，`AddWordFromFile` 按文件名取 `php.kwd`，
  并保留它按 `#<颜色>,..` 分段的结构。
- **`&` 拼接**：表达式层的字符串加法。

改完的结果（`npm run verify` 可复现）：67/67 完整解释，未支持 0 条，近似 7 处；
规则总量只增不减 —— 条目 +41 条、关键字 +19 组，没有哪个语法少了解释出来的规则。

## 两个外壳

界面只有一份（`index.html` + `js/` + `css/` + `assets/`），外面套的"壳"有两套：

| 外壳 | 目录 | 安装包 | 装完 | 依赖 |
|---|---|---|---|---|
| **WebView2（默认）** | `shell/`（Rust + wry/tao） | **846 KB** | 2.19 MB | 系统的 Edge WebView2 运行时 |
| Electron（备用） | `desktop/` + `server.mjs` | 108 MB | 311 MB | 无，自带 Chromium |

**为什么能小两个数量级**：EverEdit 不到 5 MB，是因为它纯 Win32、渲染和语法引擎都自己写。MiniEdit 的
界面是 HTML/CSS/JS，Electron 版本质上附带了一整个 Chromium（`MiniEdit.exe` 未压缩就 238 MB）。
换成 WebView2 后，浏览器由系统提供，我们只剩：

| 部分 | 大小 |
|---|---|
| `MiniEdit.exe`（Rust 外壳） | 955 KB |
| `WebView2Loader.dll` | 162 KB |
| 前端 + 75 个 `.mac` + 24 套主题 | 1.3 MB |
| 安装包（LZMA 压完） | **868 KB** |

Electron 版为保留"没有 WebView2 也能跑"这条退路，一行没删；`npm run dist` 仍可出 108 MB 的包。

### 外壳差在哪

WebView2 版用 tao，没有跨平台菜单栏 API，所以**没有菜单条**：文件/编辑/查看的加速键改由前端
`document` 级 keydown 接管（Ctrl+N/O/S/Shift+S/W、Ctrl+=/−/0、Alt+Z、Ctrl+L…都通）。
另外 tao 的 `CloseRequested` 拦不住关窗，没法像 Electron 那样弹"要保存吗"，改成**未保存内容快照**：
改到 1.2 秒后自动写 `%APPDATA%/MiniEdit/recovery.json`，下次启动恢复成带 ● 的标签页，点 × 直接走人也不丢字。
快照不盲信：启动时先跟磁盘对账——一样就按干净文件开；磁盘只是接着往后写了（快照是它的前缀）就用磁盘的；
两边都改过才算真冲突，磁盘开一个标签、快照另存成「（上次未保存）」，谁都不覆盖。
窗口重新获得焦点时还会比一次 `mtime`，别的程序改过就自动重新载入（只对没有未保存改动的标签），`F5` 可手动重读。

## 没做的，以及为什么

| 能力 | 状态 | 原因 |
|---|---|---|
| 十六进制视图 | 未实现 | 原版由 `hexedit.dll` 提供，二进制文件目前直接拒绝打开并提示 |
| 文件树侧栏 | 未实现 | 原版由 `shelltree.dll` 提供 |
| 宏 / `.esm` 模式 | 未实现 | 原版跑 JS 宏，需要另一套运行沙箱 |
| 大文件 | 部分 | 高亮上限 4000 行，超过部分按纯文本显示；打开上限 32MB |
| 文件关联 | 未做 | 安装器不抢 `.txt` 默认程序；需要时可右键"打开方式"选择 MiniEdit |

## 踩过的坑

- `CreateRegion` 第 4 个参数不是"是否跨行"，判据是结束符里是否含 `$`；
- `setting.ini` 是 UTF-16LE，`.mac` 里还有 GBK，编码要逐个判而不是统一按 UTF-8；
- 主题键名大小写与 `const.mac` 的常量名不一致，匹配时统一转小写；
- VBScript 的标识符不区分大小写——`rline20` 和 `rLine20` 是同一个变量，按大小写敏感查会漏掉一整个区域；
- `Sub` 过程可以写在调用之后（`nsis.mac` 就是这样），所以要先登记、再执行；
- `php.kwd` 不是「一行一个词」的平表：它按 `#16,1,0` 这样的段头分段，第一个数是颜色索引，
  整份表有四段、四种颜色，当成一段处理会把内置函数全涂成关键字色。
- wry 在 `windows-gnu` 工具链下能直接编（WebView2 的导入库由 `webview2-com-sys` 自带），
  但运行时**必须把 `WebView2Loader.dll` 放到 exe 旁边**，否则进程 236 毫秒就静默退出，一个字都不输出；
- tao 0.30 的 `WindowEvent::CloseRequested` 是空变体，**拦不住关窗**（winit 那些版本才有 `api`），
  所以"未保存要提示"改成了恢复快照；也没有菜单模块，`with_menu` 只收裸 `HMENU`；
- 安装包里只要出现一条 `Delete /REBOOTOK` 或 `Rename /REBOOTOK`，旧版还在运行时删不掉，
  NSIS 就把"删不掉"记成**重启后才能完成**，结束页立刻多一个"是否重启"的勾——这才是"每次安装完
  都提示重启"的真正原因（不是安装包在装驱动）。改成 Cargo 直接产出 `MiniEdit.exe`、装前
  `taskkill` 请旧版正常退出、再显式 `SetRebootFlag false`，这条提示就彻底没了；
- 「记事本里是新内容、MiniEdit 里是旧内容」不是编码问题：`recovery.json` 里存着上次退出时的缓冲区，
  启动时无脑恢复就会盖住磁盘上更新的版本；同一个文件再打开一次也只是激活那个旧标签（`addItem` 只按路径去重）。
  现在恢复前先跟磁盘对账，重新打开时会换成磁盘内容，窗口重新获得焦点还会比 `mtime` 自动跟上；
- 原生对话框会自己跑消息循环，从 WebView2 的 IPC 回调里同步弹可能卡死，要丢到独立线程再回包；
- `windows-gnu` 工具链默认按 **console** 子系统链接，双击 exe 会先弹一个黑框（不是 cmd 的锅）。
  `main.rs` 顶上必须有 `#![windows_subsystem = "windows"]`，编完可以用 PE 头里的 subsystem 字段核对：
  `0x20b` magic 之后偏移 `+68` 的值为 `2` 才是 GUI，`3` 是控制台。

## 数据来源

`syntax/` 与 `theme/` 取自 EverEdit 安装包（NSIS-2 + LZMA，7-Zip 可直接解开），
版权归原作者。本程序仅把它们当兼容性参考数据读取，不包含原版任何可执行代码。
