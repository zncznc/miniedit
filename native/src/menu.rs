// 原生 Win32 菜单栏构建（8 大主菜单 + 动态主题/语法子菜单 + 全功能命令映射）

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::PCWSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateMenu, CreatePopupMenu, DestroyMenu, SetMenu, TrackPopupMenu, HMENU,
    MF_CHECKED, MF_ENABLED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, TPM_LEFTALIGN,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN,
};

pub const ID_FILE_NEW: usize = 1001;
pub const ID_FILE_OPEN: usize = 1002;
pub const ID_FILE_OPEN_WORKSPACE: usize = 1016;
pub const ID_FILE_SAVE: usize = 1003;
pub const ID_FILE_SAVE_AS: usize = 1004;
pub const ID_FILE_SAVE_ALL: usize = 1005;
pub const ID_FILE_CLOSE: usize = 1006;
pub const ID_FILE_CLOSE_OTHERS: usize = 1007;
pub const ID_FILE_CLOSE_LEFT: usize = 1008;
pub const ID_FILE_CLOSE_RIGHT: usize = 1009;
pub const ID_FILE_CLOSE_ALL: usize = 1010;
pub const ID_FILE_RELOAD: usize = 1011;
pub const ID_FILE_REOPEN_CLOSED: usize = 1012;
pub const ID_FILE_COPY_PATH: usize = 1013;
pub const ID_FILE_COPY_NAME: usize = 1014;
pub const ID_FILE_OPEN_FOLDER: usize = 1015;
pub const ID_FILE_PRINT: usize = 1017;
pub const ID_FILE_EXIT: usize = 1019;
pub const ID_FILE_RELOAD_UTF8: usize = 1020;
pub const ID_FILE_RELOAD_GBK: usize = 1021;
pub const ID_FILE_RELOAD_UTF16LE: usize = 1022;
pub const ID_FILE_RELOAD_UTF16BE: usize = 1023;
pub const ID_FILE_TPL_HTML: usize = 1030;
pub const ID_FILE_TPL_CPP: usize = 1031;
pub const ID_FILE_TPL_JAVA: usize = 1032;
pub const ID_FILE_TPL_PHP: usize = 1033;
pub const ID_FILE_TPL_MD: usize = 1034;
pub const ID_FILE_TPL_JSON: usize = 1035;
pub const ID_SESSION_SAVE: usize = 1040;
pub const ID_SESSION_RESTORE: usize = 1041;
pub const ID_FAV_TOGGLE: usize = 1042;

pub const ID_EDIT_UNDO: usize = 2001;
pub const ID_EDIT_REDO: usize = 2002;
pub const ID_EDIT_CUT: usize = 2003;
pub const ID_EDIT_COPY: usize = 2004;
pub const ID_EDIT_PASTE: usize = 2005;
pub const ID_EDIT_CUT_APPEND: usize = 2006;
pub const ID_EDIT_COPY_APPEND: usize = 2007;
pub const ID_EDIT_DELETE_LINE: usize = 2008;
pub const ID_EDIT_DUP_LINE: usize = 2009;
pub const ID_EDIT_MOVE_UP: usize = 2010;
pub const ID_EDIT_MOVE_DOWN: usize = 2011;
pub const ID_EDIT_JOIN_LINES: usize = 2012;
pub const ID_EDIT_INDENT: usize = 2013;
pub const ID_EDIT_UNINDENT: usize = 2014;
pub const ID_EDIT_LINE_COMMENT: usize = 2015;
pub const ID_EDIT_BLOCK_COMMENT: usize = 2016;
pub const ID_EDIT_UPPER: usize = 2017;
pub const ID_EDIT_LOWER: usize = 2018;
pub const ID_EDIT_CAPITALIZE: usize = 2019;
pub const ID_EDIT_INVERT_CASE: usize = 2020;
pub const ID_EDIT_HALFWIDTH: usize = 2021;
pub const ID_EDIT_FULLWIDTH: usize = 2022;
pub const ID_EDIT_DEL_BLANK: usize = 2023;
pub const ID_EDIT_DEL_LEAD_WS: usize = 2024;
pub const ID_EDIT_DEL_TAIL_WS: usize = 2025;
pub const ID_EDIT_DEL_TO_HEAD: usize = 2026;
pub const ID_EDIT_DEL_TO_END: usize = 2027;
pub const ID_EDIT_TAB_TO_SPACE: usize = 2028;
pub const ID_EDIT_SPACE_TO_TAB: usize = 2029;
pub const ID_EDIT_INSERT_DATE: usize = 2030;
pub const ID_EDIT_INSERT_TIME: usize = 2031;
pub const ID_EDIT_READONLY: usize = 2032;
pub const ID_EDIT_HEX_MODE: usize = 2033;
pub const ID_EDIT_DEL_DUP_KEEP: usize = 2034;
pub const ID_EDIT_TRANSPOSE: usize = 2035;
pub const ID_EDIT_ALIGN_LEFT: usize = 2036;
pub const ID_EDIT_ALIGN_CENTER: usize = 2037;
pub const ID_EDIT_ALIGN_RIGHT: usize = 2038;
pub const ID_EDIT_PASTE_TAIL: usize = 2039;
pub const ID_EDIT_NEWLINE_AFTER: usize = 2040;
pub const ID_EDIT_NEWLINE_BEFORE: usize = 2041;
pub const ID_EDIT_MONITOR_CLIP: usize = 2042;
pub const ID_EDIT_DELETE_SEL: usize = 2043;
pub const ID_EDIT_OVERWRITE: usize = 2044;
pub const ID_EDIT_DEL_WORD: usize = 2045;
pub const ID_EDIT_DEL_WORD_LEFT: usize = 2046;
pub const ID_EDIT_DEL_WORD_RIGHT: usize = 2047;
pub const ID_EDIT_COPY_BOOKMARKS: usize = 2048;
pub const ID_EDIT_CUT_BOOKMARKS: usize = 2049;
pub const ID_EDIT_PASTE_INDENTED: usize = 2050;
pub const ID_EDIT_DUP_SEL: usize = 2051;
pub const ID_MARKER_COLOR_BASE: usize = 2500; // 2500..2508
pub const ID_MARKER_COLOR_CLEAR: usize = 2509;

pub const ID_SEL_ALL: usize = 3001;
pub const ID_SEL_WORD: usize = 3002;
pub const ID_SEL_QUICK_NEXT: usize = 3003;
pub const ID_SEL_BRACE: usize = 3004;
pub const ID_SEL_TO_BRACE: usize = 3005;
pub const ID_SEL_JUMP_OUT_PAIR: usize = 3006;
pub const ID_SEL_SPLIT_LINES: usize = 3007;
pub const ID_SEL_ADD_CARET_UP: usize = 3008;
pub const ID_SEL_ADD_CARET_DOWN: usize = 3009;
pub const ID_SEL_ADD_ALL: usize = 3010;
pub const ID_SEL_AUTOCOMPLETE: usize = 3011;
pub const ID_SEL_LINE: usize = 3012;

pub const ID_VIEW_ZOOM_IN: usize = 4001;
pub const ID_VIEW_ZOOM_OUT: usize = 4002;
pub const ID_VIEW_ZOOM_RESET: usize = 4003;
pub const ID_VIEW_FOLD_ALL: usize = 4004;
pub const ID_VIEW_UNFOLD_ALL: usize = 4005;
pub const ID_VIEW_FOLD_L2: usize = 4006;
pub const ID_VIEW_FOLD_L3: usize = 4007;
pub const ID_VIEW_FOLD_L4: usize = 4008;
pub const ID_VIEW_INDENT_GUIDES: usize = 4009;
pub const ID_VIEW_WHITESPACE: usize = 4010;
pub const ID_VIEW_COL_MARKER: usize = 4013;
pub const ID_VIEW_HIGHLIGHT_SEL: usize = 4014;
pub const ID_VIEW_WORD_WRAP: usize = 4015;
pub const ID_VIEW_FULLSCREEN: usize = 4011;
pub const ID_VIEW_FOCUS_MODE: usize = 4012;
pub const ID_VIEW_TOGGLE_DARK: usize = 4016;
pub const ID_VIEW_GRAYSCALE_AA: usize = 4017;
pub const ID_VIEW_TOOLBAR: usize = 4030;
pub const ID_VIEW_TABBAR: usize = 4031;
pub const ID_VIEW_STATUSBAR: usize = 4032;
pub const ID_VIEW_RULER: usize = 4033;
pub const ID_VIEW_MINIMAP: usize = 4034;
pub const ID_VIEW_STARTPAGE: usize = 4035;
pub const ID_VIEW_SPLIT_NONE: usize = 4036;
pub const ID_VIEW_SPLIT_H: usize = 4037;
pub const ID_VIEW_SPLIT_V: usize = 4038;
pub const ID_VIEW_READING_MODE: usize = 4039;
pub const ID_VIEW_HIDE_SINGLE_TAB: usize = 4040;
pub const ID_DOCK_FILES: usize = 4020;
pub const ID_DOCK_OPEN: usize = 4021;
pub const ID_DOCK_OUTLINE: usize = 4022;
pub const ID_DOCK_BOOKMARKS: usize = 4023;
pub const ID_DOCK_SNIPPETS: usize = 4026;
pub const ID_DOCK_FAVORITES: usize = 4028;
pub const ID_DOCK_GIT: usize = 4027;
pub const ID_DOCK_TOGGLE: usize = 4024;
pub const ID_PANEL_CLOSE: usize = 4025;
pub const ID_PANEL_OUTPUT: usize = 4029;

pub const ID_FIND_OPEN: usize = 5001;
pub const ID_FIND_REPLACE: usize = 5002;
pub const ID_FIND_NEXT: usize = 5003;
pub const ID_FIND_PREV: usize = 5012;
pub const ID_FIND_ALL: usize = 5009;
pub const ID_FIND_IN_FILES: usize = 5010;
pub const ID_FIND_GOTO_ANYTHING: usize = 5011;
pub const ID_FIND_GOTO_LINE: usize = 5004;
pub const ID_MARKER_TOGGLE: usize = 5005;
pub const ID_MARKER_NEXT: usize = 5006;
pub const ID_MARKER_PREV: usize = 5007;
pub const ID_MARKER_CLEAR: usize = 5008;
pub const ID_FIND_NEXT_WORD: usize = 5013;
pub const ID_FIND_PREV_WORD: usize = 5014;
pub const ID_NAV_BACK: usize = 5015;
pub const ID_NAV_FORWARD: usize = 5016;
pub const ID_NAV_LAST_EDIT: usize = 5017;

pub const ID_ENC_UTF8: usize = 6001;
pub const ID_ENC_UTF8_BOM: usize = 6002;
pub const ID_ENC_GBK: usize = 6003;
pub const ID_ENC_UTF16LE: usize = 6004;
pub const ID_ENC_UTF16BE: usize = 6005;
pub const ID_EOL_CRLF: usize = 6006;
pub const ID_EOL_LF: usize = 6007;
pub const ID_TOOL_SORT_ASC: usize = 6010;
pub const ID_TOOL_SORT_DESC: usize = 6011;
pub const ID_TOOL_SORT_DEDUP: usize = 6012;
pub const ID_TOOL_SUM_SEL: usize = 6013;
pub const ID_TOOL_SEQ_NUM: usize = 6014;
pub const ID_TOOL_B64_ENC: usize = 6015;
pub const ID_TOOL_B64_DEC: usize = 6016;
pub const ID_TOOL_STATS: usize = 6017;
pub const ID_TOOL_DIFF: usize = 6018;
pub const ID_TOOL_ENCRYPT: usize = 6019;
pub const ID_TOOL_DECRYPT: usize = 6020;
pub const ID_TOOL_DIFF_IGNORE_WS: usize = 6021;
pub const ID_TOOLS_SETTINGS: usize = 6022;
pub const ID_TOOL_SORT_ADV: usize = 6023;
pub const ID_TOOL_COLOR_PICKER: usize = 6024;
pub const ID_DOC_BATCH_CONVERT: usize = 6025;

pub const ID_JSON_FORMAT: usize = 6030;
pub const ID_JSON_MINIFY: usize = 6031;
pub const ID_JSON_SORT: usize = 6032;
pub const ID_JSON_VALIDATE: usize = 6033;
pub const ID_JSON_ESCAPE: usize = 6034;
pub const ID_JSON_UNESCAPE: usize = 6035;

pub const ID_MD_FORMAT_TABLE: usize = 6040;
pub const ID_MD_INSERT_TABLE: usize = 6041;
pub const ID_MD_TOGGLE_TASK: usize = 6042;
pub const ID_MD_HEADING_1: usize = 6043;
pub const ID_MD_HEADING_2: usize = 6044;
pub const ID_MD_HEADING_3: usize = 6045;
pub const ID_MD_BOLD: usize = 6046;
pub const ID_MD_ITALIC: usize = 6047;
pub const ID_MD_UNDERLINE: usize = 6048;
pub const ID_MD_HEADING_4: usize = 6049;
pub const ID_MD_HEADING_5: usize = 6100;
pub const ID_MD_HEADING_6: usize = 6101;
pub const ID_MD_LINK: usize = 6102;
pub const ID_MD_IMAGE: usize = 6103;
pub const ID_MD_HR: usize = 6104;
pub const ID_MD_CODE: usize = 6105;
pub const ID_MD_UL: usize = 6106;
pub const ID_MD_OL: usize = 6107;
pub const ID_MD_TASK_DONE: usize = 6108;
pub const ID_MD_QUOTE: usize = 6109;
pub const ID_MD_TOC: usize = 6110;
pub const ID_MD_PREVIEW_PANE: usize = 6111;
pub const ID_MD_EXPORT_HTML: usize = 6112;

pub const ID_GIT_REFRESH: usize = 6050;
pub const ID_GIT_COMMIT: usize = 6051;
pub const ID_GIT_PULL: usize = 6052;
pub const ID_GIT_PUSH: usize = 6053;
pub const ID_GIT_LOG: usize = 6054;
pub const ID_GIT_STAGE: usize = 6055;
pub const ID_GIT_UNSTAGE: usize = 6056;
pub const ID_GIT_DISCARD: usize = 6057;
pub const ID_GIT_DIFF: usize = 6058;
pub const ID_GIT_IGNORE: usize = 6059;
pub const ID_GIT_OPEN: usize = 6060;

pub const ID_CONFLICT_NEXT: usize = 6061;
pub const ID_CONFLICT_CURRENT: usize = 6062;
pub const ID_CONFLICT_INCOMING: usize = 6063;
pub const ID_CONFLICT_BOTH: usize = 6064;
pub const ID_CONFLICT_NEITHER: usize = 6065;
pub const ID_CONFLICT_ALL_CURRENT: usize = 6066;
pub const ID_CONFLICT_ALL_INCOMING: usize = 6067;
pub const ID_DOC_AUTOPAIR: usize = 6070;
pub const ID_DOC_WEB_PREVIEW: usize = 6071;

pub const ID_WIN_NEXT_TAB: usize = 7001;
pub const ID_WIN_PREV_TAB: usize = 7002;
pub const ID_WIN_CLONE: usize = 7003;
pub const ID_WIN_TOPMOST: usize = 7004;
pub const ID_WIN_TRANS_100: usize = 7005;
pub const ID_WIN_TRANS_85: usize = 7006;
pub const ID_WIN_TRANS_70: usize = 7007;
pub const ID_WIN_SORT_TABS: usize = 7008;

pub const ID_MACRO_RECORD: usize = 7501;
pub const ID_MACRO_PLAY: usize = 7502;
pub const ID_MACRO_REPEAT: usize = 7503;

pub const ID_HELP_ABOUT: usize = 8001;

pub const ID_THEME_BASE: usize = 10000;
pub const ID_SYNTAX_BASE: usize = 11000;
pub const ID_RECENT_BASE: usize = 12000;

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

unsafe fn add_item(menu: HMENU, id: usize, text: &str) {
    let w = wide(text);
    let _ = AppendMenuW(menu, MF_STRING, id, PCWSTR(w.as_ptr()));
}

unsafe fn add_sep(menu: HMENU) {
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
}

unsafe fn add_sub(parent: HMENU, sub: HMENU, text: &str) {
    let w = wide(text);
    let _ = AppendMenuW(parent, MF_POPUP, sub.0 as usize, PCWSTR(w.as_ptr()));
}

pub fn theme_display_name(raw: &str) -> String {
    if raw.eq_ignore_ascii_case("EverEdit.ini") {
        return "经典浅色".to_string();
    }
    if raw.eq_ignore_ascii_case("MiniEdit_Dark.ini") {
        return "经典深色".to_string();
    }
    if raw.eq_ignore_ascii_case("Markdown_Dark.ini") {
        return "Markdown 深色".to_string();
    }
    let stem = raw
        .strip_suffix(".ini")
        .or_else(|| raw.strip_suffix(".INI"))
        .unwrap_or(raw);
    stem.replace("EverEdit", "MiniEdit")
        .replace("everedit", "MiniEdit")
}

pub fn attach_menu(hwnd: HWND, themes: &[String], syntaxes: &[String], recent_files: &[String]) {
    unsafe {
        let bar = CreateMenu().unwrap();

        let m_file = CreatePopupMenu().unwrap();
        add_item(m_file, ID_FILE_NEW, "新建(&N)\tCtrl+N");
        let m_tpl = CreatePopupMenu().unwrap();
        add_item(m_tpl, ID_FILE_TPL_HTML, "HTML 文档 (.html)");
        add_item(m_tpl, ID_FILE_TPL_CPP, "C++ 源文件 (.cpp)");
        add_item(m_tpl, ID_FILE_TPL_JAVA, "Java 类 (.java)");
        add_item(m_tpl, ID_FILE_TPL_PHP, "PHP 脚本 (.php)");
        add_item(m_tpl, ID_FILE_TPL_MD, "Markdown 文档 (.md)");
        add_item(m_tpl, ID_FILE_TPL_JSON, "JSON 配置 (.json)");
        add_sub(m_file, m_tpl, "从模板新建(&T)");
        add_item(m_file, ID_FILE_OPEN, "打开(&O)...\tCtrl+O");
        add_item(m_file, ID_FILE_OPEN_WORKSPACE, "打开文件夹...");
        let m_recent = CreatePopupMenu().unwrap();
        if recent_files.is_empty() {
            add_item_state(m_recent, 0, "(暂无最近文件)", false, false);
        } else {
            for (i, p) in recent_files.iter().take(16).enumerate() {
                add_item(m_recent, ID_RECENT_BASE + i, p);
            }
        }
        add_sub(m_file, m_recent, "最近的文件");
        let m_sess = CreatePopupMenu().unwrap();
        add_item(m_sess, ID_SESSION_SAVE, "保存当前会话");
        add_item(m_sess, ID_SESSION_RESTORE, "恢复上次会话");
        add_sub(m_file, m_sess, "会话管理");
        add_item(m_file, ID_FILE_REOPEN_CLOSED, "恢复刚关闭的文件\tCtrl+Shift+T");
        add_item(m_file, ID_FILE_RELOAD, "重新载入(&R)\tF5");
        let m_reload_enc = CreatePopupMenu().unwrap();
        add_item(m_reload_enc, ID_FILE_RELOAD_UTF8, "UTF-8");
        add_item(m_reload_enc, ID_FILE_RELOAD_GBK, "GBK");
        add_item(m_reload_enc, ID_FILE_RELOAD_UTF16LE, "UTF-16 LE");
        add_item(m_reload_enc, ID_FILE_RELOAD_UTF16BE, "UTF-16 BE");
        add_sub(m_file, m_reload_enc, "指定编码加载(&E)");
        add_sep(m_file);
        add_item(m_file, ID_FILE_SAVE, "保存(&S)\tCtrl+S");
        add_item(m_file, ID_FILE_SAVE_AS, "另存为(&A)...\tCtrl+Shift+S");
        add_item(m_file, ID_FILE_SAVE_ALL, "全部保存");
        add_item(m_file, ID_FAV_TOGGLE, "收藏/取消收藏当前文件");
        add_sep(m_file);
        add_item(m_file, ID_FILE_COPY_PATH, "复制完整路径");
        add_item(m_file, ID_FILE_COPY_NAME, "复制文件名");
        add_item(m_file, ID_FILE_OPEN_FOLDER, "打开所在文件夹");
        add_item(m_file, ID_FILE_PRINT, "打印 / 打印预览...\tCtrl+P");
        add_sep(m_file);
        add_item(m_file, ID_FILE_CLOSE, "关闭(&C)\tCtrl+W");
        add_item(m_file, ID_FILE_CLOSE_OTHERS, "关闭其它窗口");
        add_item(m_file, ID_FILE_CLOSE_LEFT, "关闭左侧窗口");
        add_item(m_file, ID_FILE_CLOSE_RIGHT, "关闭右侧窗口");
        add_item(m_file, ID_FILE_CLOSE_ALL, "关闭全部");
        add_sep(m_file);
        add_item(m_file, ID_FILE_EXIT, "退出(&X)\tAlt+F4");
        add_sub(bar, m_file, "文件(&F)");

        let m_edit = CreatePopupMenu().unwrap();
        add_item(m_edit, ID_EDIT_UNDO, "撤销(&U)\tCtrl+Z");
        add_item(m_edit, ID_EDIT_REDO, "重做(&R)\tCtrl+Y");
        add_sep(m_edit);
        add_item(m_edit, ID_EDIT_CUT, "剪切(&T)\tCtrl+X");
        add_item(m_edit, ID_EDIT_COPY, "复制(&C)\tCtrl+C");
        add_item(m_edit, ID_EDIT_PASTE, "粘贴(&P)\tCtrl+V");
        add_item(m_edit, ID_EDIT_CUT_APPEND, "剪切并追加");
        add_item(m_edit, ID_EDIT_COPY_APPEND, "复制并追加");
        add_sep(m_edit);
        let m_line = CreatePopupMenu().unwrap();
        add_item(m_line, ID_EDIT_DUP_LINE, "复制当前行\tCtrl+J");
        add_item(m_line, ID_EDIT_DELETE_LINE, "删除当前行\tCtrl+L");
        add_item(m_line, ID_EDIT_MOVE_UP, "上移当前行\tAlt+Up");
        add_item(m_line, ID_EDIT_MOVE_DOWN, "下移当前行\tAlt+Down");
        add_item(m_line, ID_EDIT_JOIN_LINES, "合并行");
        add_item(m_line, ID_EDIT_INDENT, "增加缩进\tCtrl+I");
        add_item(m_line, ID_EDIT_UNINDENT, "减少缩进\tCtrl+Shift+I");
        add_item(m_line, ID_EDIT_LINE_COMMENT, "行注释/取消注释\tCtrl+/");
        add_item(m_line, ID_EDIT_BLOCK_COMMENT, "块注释/取消注释\tCtrl+Shift+/");
        add_sub(m_edit, m_line, "行与注释(&L)");

        let m_del = CreatePopupMenu().unwrap();
        add_item(m_del, ID_EDIT_DEL_BLANK, "删除空行");
        add_item(m_del, ID_EDIT_DEL_DUP_KEEP, "删除重复行（保序）");
        add_item(m_del, ID_EDIT_DEL_LEAD_WS, "删除行首空白");
        add_item(m_del, ID_EDIT_DEL_TAIL_WS, "删除行尾空白");
        add_item(m_del, ID_EDIT_DEL_WORD, "删除当前单词");
        add_item(m_del, ID_EDIT_DEL_WORD_LEFT, "向左删除单词\tCtrl+Backspace");
        add_item(m_del, ID_EDIT_DEL_WORD_RIGHT, "向右删除单词\tCtrl+Delete");
        add_item(m_del, ID_EDIT_DEL_TO_HEAD, "删除至行首");
        add_item(m_del, ID_EDIT_DEL_TO_END, "删除至行尾");
        add_sub(m_edit, m_del, "删除空白(&D)");

        let m_fmt = CreatePopupMenu().unwrap();
        add_item(m_fmt, ID_EDIT_UPPER, "转为大写\tCtrl+U");
        add_item(m_fmt, ID_EDIT_LOWER, "转为小写\tCtrl+Shift+U");
        add_item(m_fmt, ID_EDIT_CAPITALIZE, "首字母大写");
        add_item(m_fmt, ID_EDIT_INVERT_CASE, "大小写反转");
        add_sep(m_fmt);
        add_item(m_fmt, ID_EDIT_HALFWIDTH, "全角转半角");
        add_item(m_fmt, ID_EDIT_FULLWIDTH, "半角转全角");
        add_sep(m_fmt);
        add_item(m_fmt, ID_EDIT_TAB_TO_SPACE, "Tab 转为 4 空格");
        add_item(m_fmt, ID_EDIT_SPACE_TO_TAB, "4 空格转为 Tab");
        add_sep(m_fmt);
        add_item(m_fmt, ID_EDIT_ALIGN_LEFT, "左对齐");
        add_item(m_fmt, ID_EDIT_ALIGN_CENTER, "居中对齐");
        add_item(m_fmt, ID_EDIT_ALIGN_RIGHT, "右对齐");
        add_item(m_fmt, ID_EDIT_TRANSPOSE, "交换字符\tCtrl+T");
        add_sub(m_edit, m_fmt, "转换格式(&F)");

        add_sep(m_edit);
        add_item(m_edit, ID_EDIT_PASTE_TAIL, "粘贴到行尾");
        add_item(m_edit, ID_EDIT_PASTE_INDENTED, "缩进粘贴（保持缩进）");
        add_item(m_edit, ID_EDIT_COPY_BOOKMARKS, "复制书签标记行");
        add_item(m_edit, ID_EDIT_CUT_BOOKMARKS, "剪切书签标记行");
        add_item(m_edit, ID_EDIT_DUP_SEL, "重复选区/当前行");
        add_item(m_edit, ID_EDIT_NEWLINE_AFTER, "下方插入空行\tCtrl+Enter");
        add_item(m_edit, ID_EDIT_NEWLINE_BEFORE, "上方插入空行\tCtrl+Shift+Enter");
        add_item(m_edit, ID_EDIT_INSERT_DATE, "插入当前日期");
        add_item(m_edit, ID_EDIT_INSERT_TIME, "插入当前时间");
        let m_hl = CreatePopupMenu().unwrap();
        for i in 0..8 {
            add_item(m_hl, ID_MARKER_COLOR_BASE + i, &format!("标记选中词（颜色 {}）", i + 1));
        }
        add_sep(m_hl);
        add_item(m_hl, ID_MARKER_COLOR_CLEAR, "清除全部颜色标记");
        add_sub(m_edit, m_hl, "8 色标记高亮(&H)");
        add_sep(m_edit);
        add_item(m_edit, ID_EDIT_OVERWRITE, "切换覆写/插入模式\tInsert");
        add_item(m_edit, ID_EDIT_MONITOR_CLIP, "切换剪贴板监视器");
        add_item(m_edit, ID_EDIT_READONLY, "切换只读保护");
        add_item(m_edit, ID_EDIT_HEX_MODE, "切换十六进制视图 (HEX)");
        add_sub(bar, m_edit, "编辑(&E)");

        let m_sel = CreatePopupMenu().unwrap();
        add_item(m_sel, ID_SEL_ALL, "全选(&A)\tCtrl+A");
        add_item(m_sel, ID_SEL_WORD, "选择当前单词\tAlt+W");
        add_item(m_sel, ID_SEL_LINE, "选择整行");
        add_item(m_sel, ID_SEL_QUICK_NEXT, "选择下一处相同词\tCtrl+D");
        add_item(m_sel, ID_SEL_ADD_ALL, "全选所有匹配加多光标\tCtrl+Shift+D");
        add_sep(m_sel);
        add_item(m_sel, ID_SEL_SPLIT_LINES, "选区拆分为多行光标\tCtrl+Shift+L");
        add_item(m_sel, ID_SEL_ADD_CARET_UP, "向上添加光标\tCtrl+Alt+Up");
        add_item(m_sel, ID_SEL_ADD_CARET_DOWN, "向下添加光标\tCtrl+Alt+Down");
        add_sep(m_sel);
        add_item(m_sel, ID_SEL_BRACE, "跳到匹配括号\tCtrl+]");
        add_item(m_sel, ID_SEL_TO_BRACE, "选中到匹配括号\tCtrl+Shift+]");
        add_item(m_sel, ID_SEL_JUMP_OUT_PAIR, "跳出括号/引号\tCtrl+`");
        add_sep(m_sel);
        add_item(m_sel, ID_SEL_AUTOCOMPLETE, "代码自动补全\tCtrl+Space");
        add_sub(bar, m_sel, "选择(&S)");

        let m_view = CreatePopupMenu().unwrap();
        add_item(m_view, ID_VIEW_ZOOM_IN, "放大字体\tCtrl+=");
        add_item(m_view, ID_VIEW_ZOOM_OUT, "缩小字体\tCtrl+-");
        add_item(m_view, ID_VIEW_ZOOM_RESET, "重置字体\tCtrl+0");
        add_sep(m_view);
        let m_ui = CreatePopupMenu().unwrap();
        add_item(m_ui, ID_VIEW_TOOLBAR, "主工具条");
        add_item(m_ui, ID_VIEW_TABBAR, "标签栏");
        add_item(m_ui, ID_VIEW_STATUSBAR, "状态栏");
        add_item(m_ui, ID_VIEW_RULER, "列标尺");
        add_item(m_ui, ID_VIEW_MINIMAP, "代码缩略图");
        add_item(m_ui, ID_VIEW_STARTPAGE, "开始页");
        add_sub(m_view, m_ui, "界面元素(&U)");
        let m_split = CreatePopupMenu().unwrap();
        add_item(m_split, ID_VIEW_SPLIT_NONE, "取消分屏");
        add_item(m_split, ID_VIEW_SPLIT_H, "水平分屏（上下）");
        add_item(m_split, ID_VIEW_SPLIT_V, "垂直分屏（左右）");
        add_sub(m_view, m_split, "分屏视图(&S)");
        add_sep(m_view);
        add_item(m_view, ID_VIEW_INDENT_GUIDES, "显示缩进参考线");
        add_item(m_view, ID_VIEW_WHITESPACE, "显示空白字符与换行符");
        add_item(m_view, ID_VIEW_COL_MARKER, "显示 80 列标线");
        add_item(m_view, ID_VIEW_HIGHLIGHT_SEL, "选中词全篇高亮");
        add_item(m_view, ID_VIEW_WORD_WRAP, "自动换行\tAlt+Z");
        add_item(m_view, ID_VIEW_HIDE_SINGLE_TAB, "单文件时自动隐藏标签栏");
        add_item(m_view, ID_MD_PREVIEW_PANE, "内置分屏 Markdown 预览");
        add_item(m_view, ID_VIEW_READING_MODE, "阅览模式（居中舒适列宽）");
        add_item(m_view, ID_VIEW_TOGGLE_DARK, "深色主题切换(&D)\tCtrl+Alt+D");
        add_item(m_view, ID_VIEW_GRAYSCALE_AA, "深色主题灰度平滑 (DirectWrite)");
        add_item(m_view, ID_VIEW_FOCUS_MODE, "专注模式\tCtrl+K");
        add_item(m_view, ID_VIEW_FULLSCREEN, "全屏切换\tF11");
        add_sep(m_view);
        let m_dock = CreatePopupMenu().unwrap();
        add_item(m_dock, ID_DOCK_TOGGLE, "显示/隐藏侧栏\tCtrl+B");
        add_sep(m_dock);
        add_item(m_dock, ID_DOCK_FILES, "文件管理器");
        add_item(m_dock, ID_DOCK_OPEN, "打开的文件");
        add_item(m_dock, ID_DOCK_OUTLINE, "大纲视图");
        add_item(m_dock, ID_DOCK_BOOKMARKS, "书签管理器");
        add_item(m_dock, ID_DOCK_SNIPPETS, "代码片段");
        add_item(m_dock, ID_DOCK_FAVORITES, "收藏夹");
        add_item(m_dock, ID_DOCK_GIT, "Git 面板(&G)\tCtrl+Shift+G");
        add_sep(m_dock);
        add_item(m_dock, ID_PANEL_OUTPUT, "输出窗口");
        add_item(m_dock, ID_PANEL_CLOSE, "关闭底部结果面板");
        add_sub(m_view, m_dock, "停靠面板(&D)");
        add_sep(m_view);
        let m_fold = CreatePopupMenu().unwrap();
        add_item(m_fold, ID_VIEW_FOLD_ALL, "折叠全部");
        add_item(m_fold, ID_VIEW_UNFOLD_ALL, "展开全部");
        add_sep(m_fold);
        add_item(m_fold, ID_VIEW_FOLD_L2, "折叠至第 2 级");
        add_item(m_fold, ID_VIEW_FOLD_L3, "折叠至第 3 级");
        add_item(m_fold, ID_VIEW_FOLD_L4, "折叠至第 4 级");
        add_sub(m_view, m_fold, "代码折叠(&F)");
        add_sep(m_view);

        let m_theme = CreatePopupMenu().unwrap();
        for (i, t) in themes.iter().enumerate() {
            let label = theme_display_name(t);
            add_item(m_theme, ID_THEME_BASE + i, &label);
        }
        add_sub(m_view, m_theme, "配色主题(&T)");

        let m_syntax = CreatePopupMenu().unwrap();
        for (i, s) in syntaxes.iter().enumerate() {
            let label = s.strip_suffix(".mac").unwrap_or(s);
            add_item(m_syntax, ID_SYNTAX_BASE + i, label);
        }
        add_sub(m_view, m_syntax, "语法高亮(&Y)");
        add_sub(bar, m_view, "查看(&V)");

        let m_find = CreatePopupMenu().unwrap();
        add_item(m_find, ID_FIND_OPEN, "查找(&F)...\tCtrl+F");
        add_item(m_find, ID_FIND_REPLACE, "替换(&R)...\tCtrl+H");
        add_item(m_find, ID_FIND_NEXT, "查找下一个(&N)\tF3");
        add_item(m_find, ID_FIND_PREV, "查找上一个(&P)\tShift+F3");
        add_item(m_find, ID_FIND_NEXT_WORD, "查找下一个单词\tCtrl+F3");
        add_item(m_find, ID_FIND_PREV_WORD, "查找上一个单词\tCtrl+Shift+F3");
        add_item(m_find, ID_FIND_ALL, "查找全部（当前文件）");
        add_item(m_find, ID_FIND_IN_FILES, "在文件中查找和替换...\tCtrl+Shift+F");
        add_sep(m_find);
        add_item(m_find, ID_FIND_GOTO_ANYTHING, "快速跳转 (Goto Anything)\tCtrl+P");
        add_item(m_find, ID_FIND_GOTO_LINE, "转到行 / 字节偏移(&G)...\tCtrl+G");
        add_item(m_find, ID_NAV_BACK, "上一个光标位置\tAlt+Left");
        add_item(m_find, ID_NAV_FORWARD, "下一个光标位置\tAlt+Right");
        add_item(m_find, ID_NAV_LAST_EDIT, "上一个编辑位置");
        add_sep(m_find);
        add_item(m_find, ID_MARKER_TOGGLE, "切换书签\tCtrl+F2");
        add_item(m_find, ID_MARKER_NEXT, "下一个书签\tF2");
        add_item(m_find, ID_MARKER_PREV, "上一个书签\tShift+F2");
        add_item(m_find, ID_MARKER_CLEAR, "清除全部书签");
        add_sub(bar, m_find, "查找(&S)");

        let m_tool = CreatePopupMenu().unwrap();
        let m_doc = CreatePopupMenu().unwrap();
        let m_enc = CreatePopupMenu().unwrap();
        add_item(m_enc, ID_ENC_UTF8, "UTF-8");
        add_item(m_enc, ID_ENC_UTF8_BOM, "UTF-8 BOM");
        add_item(m_enc, ID_ENC_GBK, "GBK");
        add_item(m_enc, ID_ENC_UTF16LE, "UTF-16 LE");
        add_item(m_enc, ID_ENC_UTF16BE, "UTF-16 BE");
        add_sub(m_doc, m_enc, "转换文件编码(&E)");
        let m_eol = CreatePopupMenu().unwrap();
        add_item(m_eol, ID_EOL_CRLF, "Windows (CRLF)");
        add_item(m_eol, ID_EOL_LF, "Unix (LF)");
        add_sub(m_doc, m_eol, "转换换行符(&L)");
        add_sep(m_doc);
        add_item(m_doc, ID_DOC_AUTOPAIR, "自动配对括号/引号");
        add_item(m_doc, ID_DOC_BATCH_CONVERT, "批量转码・换行符...");
        add_item(m_doc, ID_DOC_WEB_PREVIEW, "外部浏览器预览 (Markdown/HTML)");
        add_sub(bar, m_doc, "文档(&D)");
        add_item(m_tool, ID_TOOL_SORT_ASC, "排序（升序）\tF9");
        add_item(m_tool, ID_TOOL_SORT_DESC, "排序（降序）\tShift+F9");
        add_item(m_tool, ID_TOOL_SORT_DEDUP, "排序并去重");
        add_item(m_tool, ID_TOOL_SORT_ADV, "高级排序...");
        add_item(m_tool, ID_TOOL_SEQ_NUM, "插入序列...");
        add_item(m_tool, ID_TOOL_COLOR_PICKER, "取色器...");
        add_item(m_tool, ID_TOOL_SUM_SEL, "选区数字求和");
        add_sep(m_tool);
        add_item(m_tool, ID_TOOL_B64_ENC, "Base64 编码");
        add_item(m_tool, ID_TOOL_B64_DEC, "Base64 解码");
        add_item(m_tool, ID_TOOL_ENCRYPT, "文本加密");
        add_item(m_tool, ID_TOOL_DECRYPT, "文本解密");
        let m_json = CreatePopupMenu().unwrap();
        add_item(m_json, ID_JSON_FORMAT, "格式化 JSON");
        add_item(m_json, ID_JSON_MINIFY, "压缩 JSON");
        add_item(m_json, ID_JSON_SORT, "排序并格式化 JSON");
        add_sep(m_json);
        add_item(m_json, ID_JSON_VALIDATE, "校验 JSON");
        add_item(m_json, ID_JSON_ESCAPE, "转义选区");
        add_item(m_json, ID_JSON_UNESCAPE, "反转义选区");
        add_sub(m_tool, m_json, "JSON 工具(&J)");

        let m_md = CreatePopupMenu().unwrap();
        add_item(m_md, ID_MD_BOLD, "加粗 (**文本**)");
        add_item(m_md, ID_MD_ITALIC, "倾斜 (*文本*)");
        add_item(m_md, ID_MD_UNDERLINE, "下划线 (<u>文本</u>)");
        add_sep(m_md);
        add_item(m_md, ID_MD_HEADING_1, "切换一级标题 (#)");
        add_item(m_md, ID_MD_HEADING_2, "切换二级标题 (##)");
        add_item(m_md, ID_MD_HEADING_3, "切换三级标题 (###)");
        add_item(m_md, ID_MD_HEADING_4, "切换四级标题 (####)");
        add_item(m_md, ID_MD_HEADING_5, "切换五级标题 (#####)");
        add_item(m_md, ID_MD_HEADING_6, "切换六级标题 (######)");
        add_sep(m_md);
        add_item(m_md, ID_MD_LINK, "插入链接");
        add_item(m_md, ID_MD_IMAGE, "插入图片");
        add_item(m_md, ID_MD_HR, "插入水平分割线");
        add_item(m_md, ID_MD_CODE, "行内代码 / 代码块");
        add_item(m_md, ID_MD_UL, "切换无序列表");
        add_item(m_md, ID_MD_OL, "切换有序列表");
        add_item(m_md, ID_MD_TOGGLE_TASK, "切换未完成任务 (- [ ])");
        add_item(m_md, ID_MD_TASK_DONE, "切换已完成任务 (- [x])");
        add_item(m_md, ID_MD_QUOTE, "切换引用块");
        add_item(m_md, ID_MD_TOC, "生成目录 (TOC)");
        add_sep(m_md);
        add_item(m_md, ID_MD_FORMAT_TABLE, "格式化 GFM 表格");
        add_item(m_md, ID_MD_INSERT_TABLE, "插入 3×3 表格骨架");
        add_sep(m_md);
        add_item(m_md, ID_MD_PREVIEW_PANE, "内置分屏实时预览");
        add_item(m_md, ID_DOC_WEB_PREVIEW, "外部浏览器预览");
        add_item(m_md, ID_MD_EXPORT_HTML, "导出为 HTML...");
        add_sub(m_tool, m_md, "Markdown 工具(&M)");

        let m_git = CreatePopupMenu().unwrap();
        add_item(m_git, ID_DOCK_GIT, "打开 Git 面板\tCtrl+Shift+G");
        add_item(m_git, ID_GIT_REFRESH, "刷新 Git 状态");
        add_item(m_git, ID_GIT_COMMIT, "提交更改...");
        add_item(m_git, ID_GIT_PULL, "拉取 (fast-forward)");
        add_item(m_git, ID_GIT_PUSH, "推送");
        add_item(m_git, ID_GIT_LOG, "查看最近提交日志");
        add_sep(m_git);
        add_item(m_git, ID_CONFLICT_NEXT, "跳转到下一处冲突");
        add_item(m_git, ID_CONFLICT_CURRENT, "冲突：采用当前更改");
        add_item(m_git, ID_CONFLICT_INCOMING, "冲突：采用传入更改");
        add_item(m_git, ID_CONFLICT_BOTH, "冲突：保留两者");
        add_item(m_git, ID_CONFLICT_NEITHER, "冲突：都不要");
        add_sep(m_git);
        add_item(m_git, ID_CONFLICT_ALL_CURRENT, "全部冲突采用当前");
        add_item(m_git, ID_CONFLICT_ALL_INCOMING, "全部冲突采用传入");
        add_sub(m_tool, m_git, "Git 与合并冲突(&G)");

        add_sep(m_tool);
        add_item(m_tool, ID_TOOL_STATS, "文档字数统计");
        add_item(m_tool, ID_TOOL_DIFF, "文件差异对比 (Diff，含行内差异)...");
        add_item(m_tool, ID_TOOL_DIFF_IGNORE_WS, "文件差异对比（忽略空白与大小写）...");
        add_sep(m_tool);
        add_item(m_tool, ID_TOOLS_SETTINGS, "设置 / 首选项(&S)...");
        add_sub(bar, m_tool, "工具(&T)");

        let m_macro = CreatePopupMenu().unwrap();
        add_item(m_macro, ID_MACRO_RECORD, "开始/停止录制宏\tCtrl+Shift+R");
        add_item(m_macro, ID_MACRO_PLAY, "回放宏\tCtrl+Shift+P");
        add_item(m_macro, ID_MACRO_REPEAT, "重复回放宏...");
        add_sub(bar, m_macro, "宏(&M)");

        let m_win = CreatePopupMenu().unwrap();
        add_item(m_win, ID_WIN_NEXT_TAB, "下一个标签\tCtrl+Tab");
        add_item(m_win, ID_WIN_PREV_TAB, "上一个标签\tCtrl+Shift+Tab");
        add_item(m_win, ID_WIN_SORT_TABS, "按名称排序标签");
        add_sep(m_win);
        add_item(m_win, ID_WIN_CLONE, "克隆当前标签");
        add_item(m_win, ID_WIN_TOPMOST, "窗口置顶切换");
        add_sep(m_win);
        add_item(m_win, ID_WIN_TRANS_100, "透明度 100%（不透明）");
        add_item(m_win, ID_WIN_TRANS_85, "透明度 85%");
        add_item(m_win, ID_WIN_TRANS_70, "透明度 70%");
        add_sub(bar, m_win, "窗口(&W)");

        let m_help = CreatePopupMenu().unwrap();
        add_item(m_help, ID_VIEW_STARTPAGE, "打开开始页");
        add_item(m_help, ID_HELP_ABOUT, "关于 MiniEdit");
        add_sub(bar, m_help, "帮助(&H)");

        let _ = SetMenu(hwnd, bar);
    }
}

pub struct EditorContextState {
    pub has_selection: bool,
    pub read_only: bool,
    pub hex_mode: bool,
    pub can_undo: bool,
    pub can_redo: bool,
}

unsafe fn add_item_state(menu: HMENU, id: usize, text: &str, enabled: bool, checked: bool) {
    let w = wide(text);
    let mut flags = MF_STRING;
    flags |= if enabled { MF_ENABLED } else { MF_GRAYED };
    if checked {
        flags |= MF_CHECKED;
    }
    let _ = AppendMenuW(menu, flags, id, PCWSTR(w.as_ptr()));
}

pub fn show_editor_context_menu(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    st: &EditorContextState,
) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu().ok()?;
        let can_edit = !st.read_only && !st.hex_mode;

        add_item_state(popup, ID_EDIT_UNDO, "撤销(&U)\tCtrl+Z", st.can_undo && can_edit, false);
        add_item_state(popup, ID_EDIT_REDO, "重做(&R)\tCtrl+Y", st.can_redo && can_edit, false);
        add_sep(popup);
        add_item_state(popup, ID_EDIT_CUT, "剪切(&T)\tCtrl+X", st.has_selection && can_edit, false);
        add_item_state(popup, ID_EDIT_COPY, "复制(&C)\tCtrl+C", st.has_selection, false);
        add_item_state(popup, ID_EDIT_PASTE, "粘贴(&P)\tCtrl+V", can_edit, false);
        add_item_state(popup, ID_EDIT_DELETE_SEL, "删除选中(&D)\tDel", st.has_selection && can_edit, false);
        add_item_state(popup, ID_SEL_ALL, "全选(&A)\tCtrl+A", true, false);
        add_sep(popup);

        let sub_sel = CreatePopupMenu().ok()?;
        add_item_state(sub_sel, ID_FIND_OPEN, "查找选中文本(&F)\tCtrl+F", st.has_selection, false);
        add_item_state(sub_sel, ID_SEL_ADD_ALL, "选中所有匹配项\tCtrl+Shift+D", true, false);
        add_item_state(sub_sel, ID_SEL_SPLIT_LINES, "拆分为多行光标\tCtrl+Shift+L", st.has_selection, false);
        add_sep(sub_sel);
        add_item_state(sub_sel, ID_EDIT_LINE_COMMENT, "切换行注释\tCtrl+/", can_edit, false);
        add_item_state(sub_sel, ID_EDIT_BLOCK_COMMENT, "切换块注释\tCtrl+Shift+/", can_edit, false);
        add_item_state(sub_sel, ID_EDIT_INDENT, "增加缩进\tTab", can_edit, false);
        add_item_state(sub_sel, ID_EDIT_UNINDENT, "减少缩进\tShift+Tab", can_edit, false);
        add_sep(sub_sel);
        add_item_state(sub_sel, ID_EDIT_UPPER, "转为大写\tCtrl+U", st.has_selection && can_edit, false);
        add_item_state(sub_sel, ID_EDIT_LOWER, "转为小写\tCtrl+L", st.has_selection && can_edit, false);
        add_item_state(sub_sel, ID_EDIT_CAPITALIZE, "首字母大写", st.has_selection && can_edit, false);
        add_item_state(sub_sel, ID_TOOL_SUM_SEL, "选区数字求和", st.has_selection, false);
        add_item_state(sub_sel, ID_TOOL_B64_ENC, "Base64 编码", st.has_selection && can_edit, false);
        add_item_state(sub_sel, ID_TOOL_B64_DEC, "Base64 解码", st.has_selection && can_edit, false);
        add_sub(popup, sub_sel, "选中文字操作(&S)");

        add_sep(popup);
        add_item_state(popup, ID_MARKER_TOGGLE, "切换书签(&B)\tCtrl+F2", true, false);
        add_item_state(popup, ID_EDIT_READONLY, "只读模式(&O)", true, st.read_only);

        let cmd = TrackPopupMenu(
            popup,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            screen_x,
            screen_y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(popup);
        if cmd.0 > 0 { Some(cmd.0 as usize) } else { None }
    }
}

pub fn show_tab_context_menu(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    tab_count: usize,
    tab_idx: usize,
    has_path: bool,
) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu().ok()?;
        add_item_state(popup, ID_FILE_CLOSE, "关闭当前标签(&C)\tCtrl+W", true, false);
        add_item_state(popup, ID_FILE_CLOSE_OTHERS, "关闭其他标签(&O)", tab_count > 1, false);
        add_item_state(popup, ID_FILE_CLOSE_LEFT, "关闭左侧标签", tab_idx > 0, false);
        add_item_state(popup, ID_FILE_CLOSE_RIGHT, "关闭右侧标签", tab_idx + 1 < tab_count, false);
        add_sep(popup);
        add_item_state(popup, ID_FILE_SAVE, "保存(&S)\tCtrl+S", true, false);
        add_item_state(popup, ID_WIN_CLONE, "克隆标签", true, false);
        add_item_state(popup, ID_FILE_COPY_PATH, "复制完整路径", has_path, false);
        add_item_state(popup, ID_FILE_COPY_NAME, "复制文件名", true, false);
        add_item_state(popup, ID_FILE_OPEN_FOLDER, "在资源管理器中打开", has_path, false);

        let cmd = TrackPopupMenu(
            popup,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            screen_x,
            screen_y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(popup);
        if cmd.0 > 0 { Some(cmd.0 as usize) } else { None }
    }
}

pub fn show_git_context_menu(
    hwnd: HWND,
    screen_x: i32,
    screen_y: i32,
    staged: bool,
    untracked: bool,
) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu().ok()?;
        add_item_state(popup, ID_GIT_OPEN, "打开文件(&O)", true, false);
        add_item_state(popup, ID_GIT_DIFF, "查看差异 (Diff)", !untracked, false);
        add_sep(popup);
        add_item_state(popup, ID_GIT_STAGE, "暂存更改 (Stage)", !staged, false);
        add_item_state(popup, ID_GIT_UNSTAGE, "取消暂存 (Unstage)", staged, false);
        add_item_state(popup, ID_GIT_DISCARD, "丢弃更改 (Discard)", !staged && !untracked, false);
        add_item_state(popup, ID_GIT_IGNORE, "加入 .gitignore", untracked, false);
        add_sep(popup);
        add_item_state(popup, ID_GIT_COMMIT, "提交更改...", true, false);
        add_item_state(popup, ID_GIT_REFRESH, "刷新", true, false);

        let cmd = TrackPopupMenu(
            popup,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            screen_x,
            screen_y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(popup);
        if cmd.0 > 0 { Some(cmd.0 as usize) } else { None }
    }
}

pub fn show_toolbar_dropdown(hwnd: HWND, screen_x: i32, screen_y: i32, btn_id: usize) -> Option<usize> {
    unsafe {
        let popup = CreatePopupMenu().ok()?;
        match btn_id {
            ID_FILE_NEW => {
                add_item(popup, ID_FILE_NEW, "空白文档\tCtrl+N");
                add_sep(popup);
                add_item(popup, ID_FILE_TPL_HTML, "HTML 文档");
                add_item(popup, ID_FILE_TPL_MD, "Markdown 文档");
                add_item(popup, ID_FILE_TPL_JSON, "JSON 文档");
                add_item(popup, ID_FILE_TPL_CPP, "C/C++ 源文件");
                add_item(popup, ID_FILE_TPL_JAVA, "Java 类");
                add_item(popup, ID_FILE_TPL_PHP, "PHP 脚本");
            }
            ID_EDIT_PASTE => {
                add_item(popup, ID_EDIT_PASTE, "粘贴\tCtrl+V");
                add_item(popup, ID_EDIT_PASTE_TAIL, "粘贴到行尾");
                add_sep(popup);
                add_item(popup, ID_EDIT_COPY_APPEND, "复制并追加");
                add_item(popup, ID_EDIT_CUT_APPEND, "剪切并追加");
            }
            ID_VIEW_WORD_WRAP => {
                add_item(popup, ID_VIEW_WORD_WRAP, "切换自动换行\tAlt+Z");
                add_item(popup, ID_VIEW_READING_MODE, "阅览模式（居中列宽）");
                add_item(popup, ID_VIEW_COL_MARKER, "显示 80 列标线");
            }
            _ => {
                let _ = DestroyMenu(popup);
                return None;
            }
        }
        let cmd = TrackPopupMenu(
            popup,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_RIGHTBUTTON,
            screen_x,
            screen_y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(popup);
        if cmd.0 > 0 { Some(cmd.0 as usize) } else { None }
    }
}
