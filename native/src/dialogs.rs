// 原生 Win32 完整对话框集合（对齐原版全部核心对话框布局与选项）
// 1. 浮动非模态「查找 / 替换」对话框 (DLG205 / DLG211)
// 2. 「在文件中查找和替换」对话框 (DLG220)
// 3. 「高级排序」对话框 (DLG229)
// 4. 「插入序列」对话框 (DLG239)
// 5. 「跳转行 / 字节偏移」对话框 (DLG265)
// 6. 「批量转码・换行符」对话框 (DLG289)
// 7. 「取色器」对话框 (DLG297)

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::PathBuf;

use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, EndPaint, FillRect, FrameRect,
    InvalidateRect, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH,
    FF_DONTCARE, FW_NORMAL, HBRUSH, HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetWindowLongPtrW,
    GetWindowRect, GetWindowTextLengthW, GetWindowTextW, LoadCursorW, MoveWindow, PeekMessageW,
    PostMessageW, RegisterClassExW, SendMessageW, SetWindowLongPtrW, SetWindowPos, SetWindowTextW,
    ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_AUTORADIOBUTTON,
    BS_DEFPUSHBUTTON, BS_GROUPBOX, BS_OWNERDRAW, BS_PUSHBUTTON, CB_ADDSTRING, CB_RESETCONTENT,
    CBS_AUTOHSCROLL, CBS_DROPDOWN, CBS_DROPDOWNLIST, ES_AUTOHSCROLL, ES_MULTILINE, ES_READONLY,
    GWLP_USERDATA, HMENU, HWND_TOP, IDC_ARROW, MSG, PM_REMOVE, SWP_NOZORDER, SW_HIDE, SW_SHOW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_CLOSE, WM_COMMAND, WM_DRAWITEM, WM_PAINT, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::search::{FilesSearchOptions, SearchOptions};
use crate::tools::{BatchConvertOptions, SeqOptions, SortMethod, SortOptions};

// 主窗口接收浮动查找对话框事件的自定义消息
pub const WM_APP_FIND_NEXT: u32 = 0x8000 + 101;
pub const WM_APP_FIND_PREV: u32 = 0x8000 + 102;
pub const WM_APP_FIND_ALL: u32 = 0x8000 + 103;
pub const WM_APP_REPLACE_ONE: u32 = 0x8000 + 104;
pub const WM_APP_REPLACE_ALL: u32 = 0x8000 + 105;
pub const WM_APP_FIND_CHANGED: u32 = 0x8000 + 106;
pub const WM_APP_FIND_CLOSED: u32 = 0x8000 + 107;

const CBN_EDITCHANGE_CODE: usize = 5;
const EN_CHANGE_CODE: usize = 0x0300;
const CB_SETEDITSEL_MSG: u32 = 0x0142;
const CB_SETCURSEL_MSG: u32 = 0x014E;
const CB_GETCURSEL_MSG: u32 = 0x0147;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn get_text(h: HWND) -> String {
    unsafe {
        let len = GetWindowTextLengthW(h);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; len as usize + 1];
        let got = GetWindowTextW(h, &mut buf);
        String::from_utf16_lossy(&buf[..got as usize])
    }
}

fn set_text(h: HWND, s: &str) {
    let w = to_wide(s);
    unsafe {
        let _ = SetWindowTextW(h, PCWSTR(w.as_ptr()));
    }
}

fn is_checked(h: HWND) -> bool {
    unsafe { SendMessageW(h, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
}

fn set_checked(h: HWND, v: bool) {
    unsafe {
        let _ = SendMessageW(h, BM_SETCHECK, WPARAM(if v { 1 } else { 0 }), LPARAM(0));
    }
}

fn make_ui_font(dpi: f32) -> HFONT {
    unsafe {
        let h = -((12.0 * (dpi / 96.0).max(1.0)).round() as i32);
        CreateFontW(
            h, 0, 0, 0, FW_NORMAL.0 as i32, 0, 0, 0,
            DEFAULT_CHARSET.0 as u32, OUT_DEFAULT_PRECIS.0 as u32, CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32, DEFAULT_PITCH.0 as u32 | FF_DONTCARE.0 as u32,
            w!("Microsoft YaHei UI"),
        )
    }
}

fn apply_font(h: HWND, font: HFONT) {
    unsafe {
        let _ = SendMessageW(h, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

fn center_pos(parent: HWND, w: i32, h: i32) -> (i32, i32) {
    let mut r = RECT::default();
    unsafe {
        if GetWindowRect(parent, &mut r).is_ok() {
            let px = r.left + ((r.right - r.left) - w) / 2;
            let py = r.top + ((r.bottom - r.top) - h) / 2;
            return (px.max(20), py.max(20));
        }
    }
    (220, 160)
}

unsafe fn mk_ctrl(
    dlg: HWND,
    hinst: windows::Win32::Foundation::HINSTANCE,
    cls: PCWSTR,
    txt: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: HFONT,
) -> HWND {
    let wt = to_wide(txt);
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        cls,
        PCWSTR(wt.as_ptr()),
        WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
        x, y, w, h,
        dlg,
        HMENU(id as _),
        hinst,
        None,
    )
    .unwrap_or_default();
    apply_font(hwnd, font);
    hwnd
}

// ============================================================
// 1. 浮动非模态「查找 / 替换」对话框 (DLG205 / DLG211)
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReplaceScope {
    CurrentFile,
    Selection,
    AllOpenFiles,
}

pub struct FindDialogState {
    pub hwnd: HWND,
    owner: HWND,
    font: HFONT,
    pub replace_expanded: bool,
    pub scope: ReplaceScope,
    pub find_history: Vec<String>,
    pub replace_history: Vec<String>,
    cmb_find: HWND,
    lbl_repl: HWND,
    cmb_repl: HWND,
    chk_case: HWND,
    chk_whole: HWND,
    chk_regex: HWND,
    chk_wrap: HWND,
    chk_ext: HWND,
    chk_next_file: HWND,
    chk_close: HWND,
    chk_inc: HWND,
    chk_hl: HWND,
    grp_scope: HWND,
    rad_cur: HWND,
    rad_sel: HWND,
    rad_all: HWND,
    btn_next: HWND,
    btn_prev: HWND,
    btn_all: HWND,
    btn_toggle_repl: HWND,
    btn_repl_one: HWND,
    btn_repl_all: HWND,
}

const ID_FD_FIND_CMB: usize = 1001;
const ID_FD_REPL_CMB: usize = 1002;
const ID_FD_NEXT: usize = 1010;
const ID_FD_PREV: usize = 1011;
const ID_FD_ALL: usize = 1012;
const ID_FD_TOGGLE_REPL: usize = 1013;
const ID_FD_REPL_ONE: usize = 1014;
const ID_FD_REPL_ALL: usize = 1015;
const ID_FD_CHK_BASE: usize = 1020;

impl FindDialogState {
    pub fn read_options(&self) -> SearchOptions {
        SearchOptions {
            query: get_text(self.cmb_find),
            replace: get_text(self.cmb_repl),
            case_sensitive: is_checked(self.chk_case),
            whole_word: is_checked(self.chk_whole),
            regex: is_checked(self.chk_regex),
            extended: is_checked(self.chk_ext),
            wrap_around: is_checked(self.chk_wrap),
            continue_next_file: is_checked(self.chk_next_file),
            close_on_find: is_checked(self.chk_close),
            highlight_all: is_checked(self.chk_hl),
            incremental: is_checked(self.chk_inc),
        }
    }

    pub fn read_scope(&self) -> ReplaceScope {
        if is_checked(self.rad_sel) {
            ReplaceScope::Selection
        } else if is_checked(self.rad_all) {
            ReplaceScope::AllOpenFiles
        } else {
            ReplaceScope::CurrentFile
        }
    }

    pub fn push_history(&mut self, query: &str, repl: &str) {
        if !query.is_empty() {
            self.find_history.retain(|s| s != query);
            self.find_history.insert(0, query.to_string());
            self.find_history.truncate(20);
            Self::refill_combo(self.cmb_find, &self.find_history, query);
        }
        if !repl.is_empty() {
            self.replace_history.retain(|s| s != repl);
            self.replace_history.insert(0, repl.to_string());
            self.replace_history.truncate(20);
            Self::refill_combo(self.cmb_repl, &self.replace_history, repl);
        }
    }

    fn refill_combo(cmb: HWND, items: &[String], current: &str) {
        unsafe {
            let _ = SendMessageW(cmb, CB_RESETCONTENT, WPARAM(0), LPARAM(0));
            for it in items {
                let wt = to_wide(it);
                let _ = SendMessageW(cmb, CB_ADDSTRING, WPARAM(0), LPARAM(wt.as_ptr() as isize));
            }
            set_text(cmb, current);
        }
    }

    pub fn set_expanded(&mut self, expanded: bool) {
        self.replace_expanded = expanded;
        unsafe {
            let sw = if expanded { SW_SHOW } else { SW_HIDE };
            let _ = ShowWindow(self.lbl_repl, sw);
            let _ = ShowWindow(self.cmb_repl, sw);
            let _ = ShowWindow(self.grp_scope, sw);
            let _ = ShowWindow(self.rad_cur, sw);
            let _ = ShowWindow(self.rad_sel, sw);
            let _ = ShowWindow(self.rad_all, sw);
            let _ = ShowWindow(self.btn_repl_one, sw);
            let _ = ShowWindow(self.btn_repl_all, sw);

            let dy = if expanded { 32 } else { 0 };
            let _ = MoveWindow(self.chk_case, 14, 46 + dy, 128, 22, true);
            let _ = MoveWindow(self.chk_regex, 14, 70 + dy, 128, 22, true);
            let _ = MoveWindow(self.chk_ext, 14, 94 + dy, 128, 22, true);
            let _ = MoveWindow(self.chk_close, 14, 118 + dy, 128, 22, true);
            let _ = MoveWindow(self.chk_hl, 14, 148 + dy, 128, 22, true);

            let _ = MoveWindow(self.chk_whole, 152, 46 + dy, 144, 22, true);
            let _ = MoveWindow(self.chk_wrap, 152, 70 + dy, 144, 22, true);
            let _ = MoveWindow(self.chk_next_file, 152, 94 + dy, 144, 22, true);
            let _ = MoveWindow(self.chk_inc, 152, 148 + dy, 144, 22, true);

            if expanded {
                let _ = MoveWindow(self.grp_scope, 14, 178 + dy, 304, 44, true);
                let _ = MoveWindow(self.rad_cur, 22, 196 + dy, 96, 20, true);
                let _ = MoveWindow(self.rad_sel, 120, 196 + dy, 72, 20, true);
                let _ = MoveWindow(self.rad_all, 194, 196 + dy, 118, 20, true);
                let _ = MoveWindow(self.btn_repl_one, 326, 140, 104, 26, true);
                let _ = MoveWindow(self.btn_repl_all, 326, 172, 104, 26, true);
            }

            set_text(self.btn_toggle_repl, if expanded { "<<查找(F)" } else { "替换>>" });
            set_text(self.hwnd, if expanded { "替换" } else { "查找" });

            let win_h = if expanded { 298 } else { 216 };
            let _ = SetWindowPos(self.hwnd, HWND_TOP, 0, 0, 452, win_h, windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE | SWP_NOZORDER);
        }
    }

    pub fn focus_query(&self, prefill: Option<&str>) {
        if let Some(s) = prefill {
            if !s.is_empty() && !s.contains('\n') {
                set_text(self.cmb_find, s);
            }
        }
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetFocus(self.cmb_find);
            let _ = SendMessageW(self.cmb_find, CB_SETEDITSEL_MSG, WPARAM(0), LPARAM(0xFFFF_0000u32 as isize));
        }
    }

    pub fn hide(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_HIDE);
            let _ = PostMessageW(self.owner, WM_APP_FIND_CLOSED, WPARAM(0), LPARAM(0));
        }
    }
}

unsafe extern "system" fn find_dlg_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FindDialogState;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let code = (wparam.0 >> 16) & 0xffff;
        let st = &mut *ptr;
        match id {
            ID_FD_NEXT | 1 => {
                let _ = PostMessageW(st.owner, WM_APP_FIND_NEXT, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            ID_FD_PREV => {
                let _ = PostMessageW(st.owner, WM_APP_FIND_PREV, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            ID_FD_ALL => {
                let _ = PostMessageW(st.owner, WM_APP_FIND_ALL, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            ID_FD_TOGGLE_REPL => {
                st.set_expanded(!st.replace_expanded);
                return LRESULT(0);
            }
            ID_FD_REPL_ONE => {
                let _ = PostMessageW(st.owner, WM_APP_REPLACE_ONE, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            ID_FD_REPL_ALL => {
                let _ = PostMessageW(st.owner, WM_APP_REPLACE_ALL, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            ID_FD_FIND_CMB if code == CBN_EDITCHANGE_CODE => {
                let _ = PostMessageW(st.owner, WM_APP_FIND_CHANGED, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            x if (ID_FD_CHK_BASE..ID_FD_CHK_BASE + 12).contains(&x) => {
                let _ = PostMessageW(st.owner, WM_APP_FIND_CHANGED, WPARAM(0), LPARAM(0));
                return LRESULT(0);
            }
            2 => {
                st.hide();
                return LRESULT(0);
            }
            _ => {}
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).hide();
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn create_find_dialog(owner: HWND, dpi: f32) -> Option<Box<FindDialogState>> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditFindDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(find_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(owner, 452, 216);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            cls,
            w!("查找"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU,
            sx + 160, sy - 60, 452, 216,
            owner,
            None,
            hinst,
            None,
        )
        .ok()?;

        let font = make_ui_font(dpi);
        let _ = mk_ctrl(hwnd, hinst, w!("STATIC"), "查找(&F):", 0, 14, 17, 56, 20, 0, font);
        let cmb_find = mk_ctrl(
            hwnd, hinst, w!("COMBOBOX"), "",
            CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32 | WS_TABSTOP.0 | 0x0020_0000,
            70, 13, 244, 220, ID_FD_FIND_CMB, font,
        );
        let lbl_repl = mk_ctrl(hwnd, hinst, w!("STATIC"), "替换(&P):", 0, 14, 49, 56, 20, 0, font);
        let cmb_repl = mk_ctrl(
            hwnd, hinst, w!("COMBOBOX"), "",
            CBS_DROPDOWN as u32 | CBS_AUTOHSCROLL as u32 | WS_TABSTOP.0 | 0x0020_0000,
            70, 45, 244, 220, ID_FD_REPL_CMB, font,
        );

        let chk_case = mk_ctrl(hwnd, hinst, w!("BUTTON"), "匹配大小写(&S)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 14, 46, 128, 22, ID_FD_CHK_BASE, font);
        let chk_regex = mk_ctrl(hwnd, hinst, w!("BUTTON"), "正则表达式(&E)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 14, 70, 128, 22, ID_FD_CHK_BASE + 1, font);
        let chk_ext = mk_ctrl(hwnd, hinst, w!("BUTTON"), "扩展(\\n,\\t)(&X)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 14, 94, 128, 22, ID_FD_CHK_BASE + 2, font);
        let chk_close = mk_ctrl(hwnd, hinst, w!("BUTTON"), "查找到即关闭(&D)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 14, 118, 128, 22, ID_FD_CHK_BASE + 3, font);
        let chk_hl = mk_ctrl(hwnd, hinst, w!("BUTTON"), "高亮匹配(&H)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 14, 148, 128, 22, ID_FD_CHK_BASE + 4, font);

        let chk_whole = mk_ctrl(hwnd, hinst, w!("BUTTON"), "全字匹配(&W)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 152, 46, 144, 22, ID_FD_CHK_BASE + 5, font);
        let chk_wrap = mk_ctrl(hwnd, hinst, w!("BUTTON"), "循环查找(&O)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 152, 70, 144, 22, ID_FD_CHK_BASE + 6, font);
        let chk_next_file = mk_ctrl(hwnd, hinst, w!("BUTTON"), "继续到下一个文件(&T)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 152, 94, 144, 22, ID_FD_CHK_BASE + 7, font);
        let chk_inc = mk_ctrl(hwnd, hinst, w!("BUTTON"), "增量查找(&I)", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, 152, 148, 144, 22, ID_FD_CHK_BASE + 8, font);

        set_checked(chk_hl, true);
        set_checked(chk_wrap, true);

        let grp_scope = mk_ctrl(hwnd, hinst, w!("BUTTON"), "范围", BS_GROUPBOX as u32, 14, 210, 304, 44, 0, font);
        let rad_cur = mk_ctrl(hwnd, hinst, w!("BUTTON"), "当前文件(&C)", BS_AUTORADIOBUTTON as u32 | WS_TABSTOP.0, 22, 228, 96, 20, ID_FD_CHK_BASE + 9, font);
        let rad_sel = mk_ctrl(hwnd, hinst, w!("BUTTON"), "选区(&L)", BS_AUTORADIOBUTTON as u32, 120, 228, 72, 20, ID_FD_CHK_BASE + 10, font);
        let rad_all = mk_ctrl(hwnd, hinst, w!("BUTTON"), "所有打开文件(&D)", BS_AUTORADIOBUTTON as u32, 194, 228, 118, 20, ID_FD_CHK_BASE + 11, font);
        set_checked(rad_cur, true);

        let btn_next = mk_ctrl(hwnd, hinst, w!("BUTTON"), "下一个(&N)", BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, 326, 12, 104, 26, ID_FD_NEXT, font);
        let btn_prev = mk_ctrl(hwnd, hinst, w!("BUTTON"), "上一个(&P)", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 326, 44, 104, 26, ID_FD_PREV, font);
        let btn_all = mk_ctrl(hwnd, hinst, w!("BUTTON"), "查找全部(&A)", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 326, 76, 104, 26, ID_FD_ALL, font);
        let btn_toggle_repl = mk_ctrl(hwnd, hinst, w!("BUTTON"), "替换>>", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 326, 108, 104, 26, ID_FD_TOGGLE_REPL, font);
        let btn_repl_one = mk_ctrl(hwnd, hinst, w!("BUTTON"), "替换(&R)", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 326, 140, 104, 26, ID_FD_REPL_ONE, font);
        let btn_repl_all = mk_ctrl(hwnd, hinst, w!("BUTTON"), "全部替换(&L)", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 326, 172, 104, 26, ID_FD_REPL_ALL, font);

        let mut st = Box::new(FindDialogState {
            hwnd, owner, font, replace_expanded: false, scope: ReplaceScope::CurrentFile,
            find_history: Vec::new(), replace_history: Vec::new(),
            cmb_find, lbl_repl, cmb_repl,
            chk_case, chk_whole, chk_regex, chk_wrap, chk_ext, chk_next_file, chk_close, chk_inc, chk_hl,
            grp_scope, rad_cur, rad_sel, rad_all,
            btn_next, btn_prev, btn_all, btn_toggle_repl, btn_repl_one, btn_repl_all,
        });
        let raw = st.as_mut() as *mut FindDialogState as isize;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, raw);
        st.set_expanded(false);
        Some(st)
    }
}

// ============================================================
// 通用模态消息循环辅助
// ============================================================

fn run_modal_loop(parent: HWND, dlg: HWND, done_flag: &mut bool, font: HFONT) {
    unsafe {
        let _ = EnableWindow(parent, false);
        let mut msg = MSG::default();
        while !*done_flag {
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == 0x0100 && msg.wParam.0 == 0x1B {
                    *done_flag = true;
                    break;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let _ = EnableWindow(parent, true);
        let _ = DestroyWindow(dlg);
        let _ = DeleteObject(font);
        let _ = SetFocus(parent);
    }
}

// ============================================================
// 2. 「在文件中查找和替换」对话框 (DLG220)
// ============================================================

pub enum FilesDialogAction {
    Search(FilesSearchOptions, SearchOptions),
    Replace(FilesSearchOptions, SearchOptions),
}

struct FilesDlgCtx {
    done: bool,
    action: Option<FilesDialogAction>,
    edt_q: HWND,
    edt_r: HWND,
    edt_dir: HWND,
    edt_filter: HWND,
    edt_excl: HWND,
    chk_case: HWND,
    chk_whole: HWND,
    chk_regex: HWND,
    chk_sub: HWND,
    chk_inv: HWND,
    chk_files_only: HWND,
    chk_bak: HWND,
}

unsafe extern "system" fn files_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut FilesDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let st = &mut *ptr;
        if id == 10 {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                set_text(st.edt_dir, &p.to_string_lossy());
            }
            return LRESULT(0);
        }
        if id == 1 || id == 3 {
            let fopts = FilesSearchOptions {
                dir: PathBuf::from(get_text(st.edt_dir).trim()),
                file_filter: get_text(st.edt_filter),
                exclude_dirs: get_text(st.edt_excl),
                include_subdirs: is_checked(st.chk_sub),
                invert_match: is_checked(st.chk_inv),
                files_only: is_checked(st.chk_files_only),
                backup_on_replace: is_checked(st.chk_bak),
            };
            let sopts = SearchOptions {
                query: get_text(st.edt_q),
                replace: get_text(st.edt_r),
                case_sensitive: is_checked(st.chk_case),
                whole_word: is_checked(st.chk_whole),
                regex: is_checked(st.chk_regex),
                ..Default::default()
            };
            st.action = Some(if id == 1 {
                FilesDialogAction::Search(fopts, sopts)
            } else {
                FilesDialogAction::Replace(fopts, sopts)
            });
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_find_in_files_dialog(
    parent: HWND,
    dpi: f32,
    prefill: &str,
    default_dir: &str,
) -> Option<FilesDialogAction> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditFilesDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(files_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 508, 306);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("在文件中查找和替换"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 508, 306, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "查找(&T):", 0, 16, 18, 66, 20, 0, font);
        let edt_q = mk_ctrl(dlg, hinst, w!("EDIT"), prefill, WS_BORDER.0 | ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 86, 15, 298, 24, 0, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "替换(&A):", 0, 16, 50, 66, 20, 0, font);
        let edt_r = mk_ctrl(dlg, hinst, w!("EDIT"), "", WS_BORDER.0 | ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 86, 47, 298, 24, 0, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "文件夹(&R):", 0, 16, 82, 66, 20, 0, font);
        let edt_dir = mk_ctrl(dlg, hinst, w!("EDIT"), default_dir, WS_BORDER.0 | ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 86, 79, 236, 24, 0, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "浏览...", BS_PUSHBUTTON as u32, 326, 79, 58, 24, 10, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "类型(&P):", 0, 16, 114, 66, 20, 0, font);
        let edt_filter = mk_ctrl(dlg, hinst, w!("EDIT"), "*.*", WS_BORDER.0 | ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 86, 111, 90, 24, 0, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "排除(&X):", 0, 184, 114, 54, 20, 0, font);
        let edt_excl = mk_ctrl(dlg, hinst, w!("EDIT"), ".git;target;node_modules;dist", WS_BORDER.0 | ES_AUTOHSCROLL as u32 | WS_TABSTOP.0, 238, 111, 146, 24, 0, font);

        let chk_case = mk_ctrl(dlg, hinst, w!("BUTTON"), "匹配大小写(&S)", BS_AUTOCHECKBOX as u32, 20, 150, 140, 22, 0, font);
        let chk_whole = mk_ctrl(dlg, hinst, w!("BUTTON"), "全字匹配(&W)", BS_AUTOCHECKBOX as u32, 180, 150, 140, 22, 0, font);
        let chk_regex = mk_ctrl(dlg, hinst, w!("BUTTON"), "正则表达式(&E)", BS_AUTOCHECKBOX as u32, 20, 176, 140, 22, 0, font);
        let chk_sub = mk_ctrl(dlg, hinst, w!("BUTTON"), "包含子文件夹(&I)", BS_AUTOCHECKBOX as u32, 180, 176, 140, 22, 0, font);
        let chk_inv = mk_ctrl(dlg, hinst, w!("BUTTON"), "查找不匹配的行(&N)", BS_AUTOCHECKBOX as u32, 20, 202, 150, 22, 0, font);
        let chk_files_only = mk_ctrl(dlg, hinst, w!("BUTTON"), "仅显示文件路径(&H)", BS_AUTOCHECKBOX as u32, 180, 202, 150, 22, 0, font);
        let chk_bak = mk_ctrl(dlg, hinst, w!("BUTTON"), "替换前备份文件 (.bak)(&B)", BS_AUTOCHECKBOX as u32, 20, 228, 220, 22, 0, font);
        set_checked(chk_sub, true);
        set_checked(chk_bak, true);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "查找(&F)", BS_DEFPUSHBUTTON as u32, 398, 15, 86, 26, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "批量替换", BS_PUSHBUTTON as u32, 398, 48, 86, 26, 3, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "关闭(&C)", BS_PUSHBUTTON as u32, 398, 81, 86, 26, 2, font);

        let mut ctx = FilesDlgCtx {
            done: false, action: None, edt_q, edt_r, edt_dir, edt_filter, edt_excl,
            chk_case, chk_whole, chk_regex, chk_sub, chk_inv, chk_files_only, chk_bak,
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        let _ = SetFocus(edt_q);
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.action
    }
}

// ============================================================
// 3. 「高级排序」对话框 (DLG229)
// ============================================================

struct SortDlgCtx {
    done: bool,
    out: Option<SortOptions>,
    rad_desc: HWND,
    rad_num: HWND,
    rad_len: HWND,
    rad_sel: HWND,
    chk_case: HWND,
    chk_dedup: HWND,
    chk_blank: HWND,
    chk_new: HWND,
}

unsafe extern "system" fn sort_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SortDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let st = &mut *ptr;
        if id == 1 {
            let method = if is_checked(st.rad_num) {
                SortMethod::Numeric
            } else if is_checked(st.rad_len) {
                SortMethod::Length
            } else {
                SortMethod::Alpha
            };
            st.out = Some(SortOptions {
                desc: is_checked(st.rad_desc),
                case_sensitive: is_checked(st.chk_case),
                dedup: is_checked(st.chk_dedup),
                remove_blank: is_checked(st.chk_blank),
                method,
                to_new_doc: is_checked(st.chk_new),
                selection_only: is_checked(st.rad_sel),
            });
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_sort_dialog(parent: HWND, dpi: f32, has_sel: bool) -> Option<SortOptions> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditSortDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(sort_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 360, 290);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("排序"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 360, 290, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "顺序", BS_GROUPBOX as u32, 16, 12, 150, 68, 0, font);
        let rad_asc = mk_ctrl(dlg, hinst, w!("BUTTON"), "升序", BS_AUTORADIOBUTTON as u32 | 0x00020000, 28, 30, 80, 20, 0, font);
        let rad_desc = mk_ctrl(dlg, hinst, w!("BUTTON"), "降序", BS_AUTORADIOBUTTON as u32, 28, 52, 80, 20, 0, font);
        set_checked(rad_asc, true);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "范围", BS_GROUPBOX as u32, 180, 12, 156, 68, 0, font);
        let rad_doc = mk_ctrl(dlg, hinst, w!("BUTTON"), "当前文档", BS_AUTORADIOBUTTON as u32 | 0x00020000, 192, 30, 96, 20, 0, font);
        let rad_sel = mk_ctrl(dlg, hinst, w!("BUTTON"), "选区", BS_AUTORADIOBUTTON as u32, 192, 52, 96, 20, 0, font);
        set_checked(if has_sel { rad_sel } else { rad_doc }, true);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "排序方法", BS_GROUPBOX as u32, 16, 88, 320, 86, 0, font);
        let rad_alpha = mk_ctrl(dlg, hinst, w!("BUTTON"), "按照字母排序", BS_AUTORADIOBUTTON as u32 | 0x00020000, 28, 106, 220, 20, 0, font);
        let rad_num = mk_ctrl(dlg, hinst, w!("BUTTON"), "按照数字排序 (01, 02... 10...)", BS_AUTORADIOBUTTON as u32, 28, 128, 260, 20, 0, font);
        let rad_len = mk_ctrl(dlg, hinst, w!("BUTTON"), "按照行长度排序", BS_AUTORADIOBUTTON as u32, 28, 150, 220, 20, 0, font);
        set_checked(rad_alpha, true);

        let chk_case = mk_ctrl(dlg, hinst, w!("BUTTON"), "匹配大小写(&S)", BS_AUTOCHECKBOX as u32, 20, 184, 130, 22, 0, font);
        let chk_dedup = mk_ctrl(dlg, hinst, w!("BUTTON"), "去除重复行", BS_AUTOCHECKBOX as u32, 160, 184, 130, 22, 0, font);
        let chk_blank = mk_ctrl(dlg, hinst, w!("BUTTON"), "去除空白行", BS_AUTOCHECKBOX as u32, 20, 208, 130, 22, 0, font);
        let chk_new = mk_ctrl(dlg, hinst, w!("BUTTON"), "排序到新文档", BS_AUTOCHECKBOX as u32, 160, 208, 130, 22, 0, font);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "排序(&S)", BS_DEFPUSHBUTTON as u32, 154, 232, 86, 26, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "取消", BS_PUSHBUTTON as u32, 250, 232, 86, 26, 2, font);

        let mut ctx = SortDlgCtx { done: false, out: None, rad_desc, rad_num, rad_len, rad_sel, chk_case, chk_dedup, chk_blank, chk_new };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.out
    }
}

// ============================================================
// 4. 「插入序列」对话框 (DLG239)
// ============================================================

struct SeqDlgCtx {
    done: bool,
    out: Option<SeqOptions>,
    edt_start: HWND,
    edt_step: HWND,
    edt_count: HWND,
    edt_pad: HWND,
    edt_prefix: HWND,
    edt_suffix: HWND,
    chk_hex: HWND,
    chk_col: HWND,
    edt_preview: HWND,
}

impl SeqDlgCtx {
    fn build(&self) -> SeqOptions {
        SeqOptions {
            start: get_text(self.edt_start).trim().parse().unwrap_or(1),
            step: get_text(self.edt_step).trim().parse().unwrap_or(1),
            count: get_text(self.edt_count).trim().parse().unwrap_or(10),
            pad_width: get_text(self.edt_pad).trim().parse().unwrap_or(0),
            hex: is_checked(self.chk_hex),
            column_insert: is_checked(self.chk_col),
            prefix: get_text(self.edt_prefix),
            suffix: get_text(self.edt_suffix),
        }
    }

    fn update_preview(&self) {
        let mut o = self.build();
        o.count = o.count.min(6);
        let txt = crate::tools::generate_sequence(&o).join("\r\n");
        set_text(self.edt_preview, &txt);
    }
}

unsafe extern "system" fn seq_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SeqDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let code = (wparam.0 >> 16) & 0xffff;
        let st = &mut *ptr;
        if id == 1 {
            st.out = Some(st.build());
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
        if code == EN_CHANGE_CODE || id == 20 {
            st.update_preview();
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_sequence_dialog(parent: HWND, dpi: f32) -> Option<SeqOptions> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditSeqDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(seq_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 360, 290);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("插入序列"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 360, 290, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "起始:", 0, 18, 18, 48, 20, 0, font);
        let edt_start = mk_ctrl(dlg, hinst, w!("EDIT"), "1", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 66, 15, 92, 24, 11, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "步长:", 0, 178, 18, 48, 20, 0, font);
        let edt_step = mk_ctrl(dlg, hinst, w!("EDIT"), "1", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 226, 15, 108, 24, 12, font);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "次数:", 0, 18, 50, 48, 20, 0, font);
        let edt_count = mk_ctrl(dlg, hinst, w!("EDIT"), "10", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 66, 47, 92, 24, 13, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "补零:", 0, 178, 50, 48, 20, 0, font);
        let edt_pad = mk_ctrl(dlg, hinst, w!("EDIT"), "0", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 226, 47, 108, 24, 14, font);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "前缀:", 0, 18, 82, 48, 20, 0, font);
        let edt_prefix = mk_ctrl(dlg, hinst, w!("EDIT"), "", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 66, 79, 92, 24, 15, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "后缀:", 0, 178, 82, 48, 20, 0, font);
        let edt_suffix = mk_ctrl(dlg, hinst, w!("EDIT"), "", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 226, 79, 108, 24, 16, font);

        let chk_hex = mk_ctrl(dlg, hinst, w!("BUTTON"), "16 进制", BS_AUTOCHECKBOX as u32, 20, 114, 110, 22, 20, font);
        let chk_col = mk_ctrl(dlg, hinst, w!("BUTTON"), "列插入（逐行附加）", BS_AUTOCHECKBOX as u32, 160, 114, 160, 22, 21, font);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "预览:", 0, 18, 142, 60, 20, 0, font);
        let edt_preview = mk_ctrl(dlg, hinst, w!("EDIT"), "", WS_BORDER.0 | ES_MULTILINE as u32 | ES_READONLY as u32, 18, 164, 316, 62, 0, font);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "插入", BS_DEFPUSHBUTTON as u32, 152, 234, 86, 26, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "取消", BS_PUSHBUTTON as u32, 248, 234, 86, 26, 2, font);

        let mut ctx = SeqDlgCtx { done: false, out: None, edt_start, edt_step, edt_count, edt_pad, edt_prefix, edt_suffix, chk_hex, chk_col, edt_preview };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        ctx.update_preview();
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.out
    }
}

// ============================================================
// 5. 「跳转行 / 字节偏移」对话框 (DLG265)
// ============================================================

pub enum JumpTarget {
    LineCol(usize, usize),
    ByteOffset { offset: isize, origin: u8 }, // 0=start, 1=caret, 2=end
}

struct JumpDlgCtx {
    done: bool,
    out: Option<JumpTarget>,
    edt: HWND,
    rad_offset: HWND,
    chk_hex: HWND,
    rad_cur: HWND,
    rad_end: HWND,
}

unsafe extern "system" fn jump_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut JumpDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let st = &mut *ptr;
        if id == 1 {
            let txt = get_text(st.edt).trim().to_string();
            if is_checked(st.rad_offset) {
                let raw = txt.strip_prefix("0x").or_else(|| txt.strip_prefix("0X")).unwrap_or(&txt);
                let parsed = if is_checked(st.chk_hex) || txt.starts_with("0x") || txt.starts_with("0X") {
                    isize::from_str_radix(raw, 16).ok()
                } else {
                    raw.parse::<isize>().ok()
                };
                if let Some(off) = parsed {
                    let origin = if is_checked(st.rad_cur) { 1 } else if is_checked(st.rad_end) { 2 } else { 0 };
                    st.out = Some(JumpTarget::ByteOffset { offset: off, origin });
                }
            } else {
                let mut parts = txt.split(':');
                let ln = parts.next().and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1);
                let col = parts.next().and_then(|s| s.trim().parse::<usize>().ok()).unwrap_or(1);
                st.out = Some(JumpTarget::LineCol(ln, col));
            }
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_jump_dialog(parent: HWND, dpi: f32, cur_line: usize, total_lines: usize) -> Option<JumpTarget> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditJumpDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(jump_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 340, 224);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("跳转"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 340, 224, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), &format!("目标 (共 {} 行，支持 行:列 或偏移):", total_lines), 0, 16, 14, 300, 20, 0, font);
        let edt = mk_ctrl(dlg, hinst, w!("EDIT"), &cur_line.to_string(), WS_BORDER.0 | ES_AUTOHSCROLL as u32, 16, 38, 296, 24, 0, font);

        let rad_line = mk_ctrl(dlg, hinst, w!("BUTTON"), "按行号跳转 (行[:列])", BS_AUTORADIOBUTTON as u32 | 0x00020000, 18, 72, 160, 20, 0, font);
        let rad_offset = mk_ctrl(dlg, hinst, w!("BUTTON"), "按字节偏移跳转", BS_AUTORADIOBUTTON as u32, 186, 72, 130, 20, 0, font);
        set_checked(rad_line, true);

        let chk_hex = mk_ctrl(dlg, hinst, w!("BUTTON"), "使用 16 进制地址(&H)", BS_AUTOCHECKBOX as u32, 18, 98, 160, 22, 0, font);
        let rad_beg = mk_ctrl(dlg, hinst, w!("BUTTON"), "文件起始", BS_AUTORADIOBUTTON as u32 | 0x00020000, 18, 126, 86, 20, 0, font);
        let rad_cur = mk_ctrl(dlg, hinst, w!("BUTTON"), "当前光标", BS_AUTORADIOBUTTON as u32, 112, 126, 86, 20, 0, font);
        let rad_end = mk_ctrl(dlg, hinst, w!("BUTTON"), "文件末尾", BS_AUTORADIOBUTTON as u32, 206, 126, 86, 20, 0, font);
        set_checked(rad_beg, true);

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "跳转(&G)", BS_DEFPUSHBUTTON as u32, 130, 158, 86, 26, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "取消", BS_PUSHBUTTON as u32, 226, 158, 86, 26, 2, font);

        let mut ctx = JumpDlgCtx { done: false, out: None, edt, rad_offset, chk_hex, rad_cur, rad_end };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        let _ = SetFocus(edt);
        let _ = SendMessageW(edt, 0x00B1, WPARAM(0), LPARAM(-1));
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.out
    }
}

// ============================================================
// 6. 「批量转码・换行符」对话框 (DLG289)
// ============================================================

struct BatchDlgCtx {
    done: bool,
    out: Option<BatchConvertOptions>,
    edt_dir: HWND,
    edt_filter: HWND,
    chk_sub: HWND,
    cmb_enc: HWND,
    cmb_eol: HWND,
}

unsafe extern "system" fn batch_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut BatchDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let st = &mut *ptr;
        if id == 10 {
            if let Some(p) = rfd::FileDialog::new().pick_folder() {
                set_text(st.edt_dir, &p.to_string_lossy());
            }
            return LRESULT(0);
        }
        if id == 1 {
            let encs = ["utf-8", "utf-8-bom", "gbk", "utf-16le", "utf-16be"];
            let eols = ["keep", "CRLF", "LF"];
            let ei = SendMessageW(st.cmb_enc, CB_GETCURSEL_MSG, WPARAM(0), LPARAM(0)).0.max(0) as usize;
            let li = SendMessageW(st.cmb_eol, CB_GETCURSEL_MSG, WPARAM(0), LPARAM(0)).0.max(0) as usize;
            st.out = Some(BatchConvertOptions {
                dir: PathBuf::from(get_text(st.edt_dir).trim()),
                filter: get_text(st.edt_filter),
                include_subdirs: is_checked(st.chk_sub),
                encoding: encs.get(ei).copied().unwrap_or("utf-8").to_string(),
                eol: eols.get(li).copied().unwrap_or("keep").to_string(),
            });
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_batch_convert_dialog(parent: HWND, dpi: f32, default_dir: &str) -> Option<BatchConvertOptions> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditBatchDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(batch_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 400, 232);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("批量转码・换行符"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 400, 232, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "文件夹:", 0, 18, 18, 58, 20, 0, font);
        let edt_dir = mk_ctrl(dlg, hinst, w!("EDIT"), default_dir, WS_BORDER.0 | ES_AUTOHSCROLL as u32, 82, 15, 224, 24, 0, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "浏览...", BS_PUSHBUTTON as u32, 312, 15, 62, 24, 10, font);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "类型:", 0, 18, 50, 58, 20, 0, font);
        let edt_filter = mk_ctrl(dlg, hinst, w!("EDIT"), "*.txt;*.md;*.rs;*.js;*.py", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 82, 47, 170, 24, 0, font);
        let chk_sub = mk_ctrl(dlg, hinst, w!("BUTTON"), "包含子目录", BS_AUTOCHECKBOX as u32, 264, 48, 110, 22, 0, font);
        set_checked(chk_sub, true);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "目标编码:", 0, 18, 86, 60, 20, 0, font);
        let cmb_enc = mk_ctrl(dlg, hinst, w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | 0x0020_0000, 82, 83, 140, 160, 0, font);
        for lbl in ["UTF-8", "UTF-8 BOM", "GBK", "UTF-16 LE", "UTF-16 BE"] {
            let wt = to_wide(lbl);
            let _ = SendMessageW(cmb_enc, CB_ADDSTRING, WPARAM(0), LPARAM(wt.as_ptr() as isize));
        }
        let _ = SendMessageW(cmb_enc, CB_SETCURSEL_MSG, WPARAM(0), LPARAM(0));

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "换行符:", 0, 18, 120, 60, 20, 0, font);
        let cmb_eol = mk_ctrl(dlg, hinst, w!("COMBOBOX"), "", CBS_DROPDOWNLIST as u32 | 0x0020_0000, 82, 117, 140, 120, 0, font);
        for lbl in ["保持不变", "Windows (CRLF)", "Unix (LF)"] {
            let wt = to_wide(lbl);
            let _ = SendMessageW(cmb_eol, CB_ADDSTRING, WPARAM(0), LPARAM(wt.as_ptr() as isize));
        }
        let _ = SendMessageW(cmb_eol, CB_SETCURSEL_MSG, WPARAM(0), LPARAM(0));

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "转换", BS_DEFPUSHBUTTON as u32, 192, 160, 86, 26, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "取消", BS_PUSHBUTTON as u32, 288, 160, 86, 26, 2, font);

        let mut ctx = BatchDlgCtx { done: false, out: None, edt_dir, edt_filter, chk_sub, cmb_enc, cmb_eol };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.out
    }
}

// ============================================================
// 7. 「取色器」对话框 (DLG297)
// ============================================================

const PALETTE_16: [&str; 16] = [
    "#000000", "#FFFFFF", "#FF0000", "#008000", "#0000FF", "#FFFF00", "#FF00FF", "#00FFFF",
    "#0078D4", "#FF8040", "#2DA44E", "#E11D48", "#7C3AED", "#F59E0B", "#64748B", "#1E1E1E",
];

struct ColorDlgCtx {
    done: bool,
    out: Option<String>,
    dlg: HWND,
    edt_r: HWND,
    edt_g: HWND,
    edt_b: HWND,
    edt_hex: HWND,
    updating: bool,
}

fn parse_hex_rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some((r, g, b))
}

impl ColorDlgCtx {
    fn swatch_rect() -> RECT {
        RECT { left: 210, top: 18, right: 326, bottom: 118 }
    }

    fn current_rgb(&self) -> (u8, u8, u8) {
        let hx = get_text(self.edt_hex);
        parse_hex_rgb(&hx).unwrap_or((0, 120, 212))
    }

    fn paint_swatch(&self, _hex: &str) {
        let rc = Self::swatch_rect();
        unsafe {
            let _ = InvalidateRect(self.dlg, Some(&rc), false);
        }
    }

    fn apply_hex(&mut self, hex: &str) {
        let clean = hex.trim().trim_start_matches('#');
        if clean.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&clean[0..2], 16),
                u8::from_str_radix(&clean[2..4], 16),
                u8::from_str_radix(&clean[4..6], 16),
            ) {
                self.updating = true;
                set_text(self.edt_r, &r.to_string());
                set_text(self.edt_g, &g.to_string());
                set_text(self.edt_b, &b.to_string());
                set_text(self.edt_hex, &format!("#{}", clean.to_uppercase()));
                self.updating = false;
                self.paint_swatch(&format!("#{}", clean));
            }
        }
    }
}

unsafe extern "system" fn color_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ColorDlgCtx;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = wparam.0 & 0xffff;
        let code = (wparam.0 >> 16) & 0xffff;
        let st = &mut *ptr;
        if id == 1 {
            let hx = get_text(st.edt_hex).trim().to_string();
            if !hx.is_empty() {
                st.out = Some(if hx.starts_with('#') { hx } else { format!("#{}", hx) });
            }
            st.done = true;
            return LRESULT(0);
        }
        if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
        if (100..116).contains(&id) {
            st.apply_hex(PALETTE_16[id - 100]);
            return LRESULT(0);
        }
        if code == EN_CHANGE_CODE && !st.updating {
            if id == 14 {
                let h = get_text(st.edt_hex);
                if h.trim_start_matches('#').len() == 6 {
                    st.apply_hex(&h);
                }
            } else if (11..=13).contains(&id) {
                let r = get_text(st.edt_r).trim().parse::<u8>().unwrap_or(0);
                let g = get_text(st.edt_g).trim().parse::<u8>().unwrap_or(0);
                let b = get_text(st.edt_b).trim().parse::<u8>().unwrap_or(0);
                let hx = format!("#{:02X}{:02X}{:02X}", r, g, b);
                st.updating = true;
                set_text(st.edt_hex, &hx);
                st.updating = false;
                st.paint_swatch(&hx);
            }
        }
    } else if msg == WM_PAINT && !ptr.is_null() {
        let st = &*ptr;
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd, &mut ps);
        let (r, g, b) = st.current_rgb();
        let rc = ColorDlgCtx::swatch_rect();
        let br = CreateSolidBrush(COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16)));
        let _ = FillRect(hdc, &rc, br);
        let _ = DeleteObject(br);
        let border = CreateSolidBrush(COLORREF(0x0088_8888));
        let _ = FrameRect(hdc, &rc, border);
        let _ = DeleteObject(border);
        let _ = EndPaint(hwnd, &ps);
        return LRESULT(0);
    } else if msg == WM_DRAWITEM {
        let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
        let id = dis.CtlID as usize;
        if (100..116).contains(&id) {
            if let Some((r, g, b)) = parse_hex_rgb(PALETTE_16[id - 100]) {
                let br = CreateSolidBrush(COLORREF((r as u32) | ((g as u32) << 8) | ((b as u32) << 16)));
                let _ = FillRect(dis.hDC, &dis.rcItem, br);
                let _ = DeleteObject(br);
                let selected = (dis.itemState.0 & ODS_SELECTED.0) != 0;
                let border_col = if selected { 0x0000_0000 } else { 0x0077_7777 };
                let border = CreateSolidBrush(COLORREF(border_col));
                let _ = FrameRect(dis.hDC, &dis.rcItem, border);
                let _ = DeleteObject(border);
            }
            return LRESULT(1);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

pub fn show_color_picker_dialog(parent: HWND, dpi: f32) -> Option<String> {
    unsafe {
        let hinst: windows::Win32::Foundation::HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let cls = w!("MiniEditColorDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(color_dlg_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(16 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);
        let (sx, sy) = center_pos(parent, 352, 232);
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(), cls, w!("取色器"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            sx, sy, 352, 232, parent, None, hinst, None,
        ).ok()?;
        let font = make_ui_font(dpi);

        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "R (0-255):", 0, 18, 20, 68, 20, 0, font);
        let edt_r = mk_ctrl(dlg, hinst, w!("EDIT"), "0", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 92, 17, 98, 22, 11, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "G (0-255):", 0, 18, 46, 68, 20, 0, font);
        let edt_g = mk_ctrl(dlg, hinst, w!("EDIT"), "120", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 92, 43, 98, 22, 12, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "B (0-255):", 0, 18, 72, 68, 20, 0, font);
        let edt_b = mk_ctrl(dlg, hinst, w!("EDIT"), "212", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 92, 69, 98, 22, 13, font);
        let _ = mk_ctrl(dlg, hinst, w!("STATIC"), "十六进制:", 0, 18, 100, 68, 20, 0, font);
        let edt_hex = mk_ctrl(dlg, hinst, w!("EDIT"), "#0078D4", WS_BORDER.0 | ES_AUTOHSCROLL as u32, 92, 97, 98, 22, 14, font);

        for idx in 0..PALETTE_16.len() {
            let col = (idx % 8) as i32;
            let row = (idx / 8) as i32;
            let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "", BS_OWNERDRAW as u32 | WS_TABSTOP.0, 18 + col * 39, 128 + row * 22, 35, 19, 100 + idx, font);
        }

        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "插入色值", BS_DEFPUSHBUTTON as u32, 150, 174, 86, 24, 1, font);
        let _ = mk_ctrl(dlg, hinst, w!("BUTTON"), "取消", BS_PUSHBUTTON as u32, 244, 174, 86, 24, 2, font);

        let mut ctx = ColorDlgCtx { done: false, out: None, dlg, edt_r, edt_g, edt_b, edt_hex, updating: false };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut ctx as *mut _ as isize);
        ctx.paint_swatch("#0078D4");
        run_modal_loop(parent, dlg, &mut ctx.done, font);
        ctx.out
    }
}
