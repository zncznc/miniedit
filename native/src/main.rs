#![windows_subsystem = "windows"]

mod bundle;
mod clipboard;
mod diff;
mod doc;
mod dock;
mod fold;
mod git;
mod highlight;
mod mac;
mod menu;
mod snippets;
mod state;
mod text;
mod theme;
mod tools;

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use windows::core::{w, Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D_POINT_2F, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Factory, ID2D1HwndRenderTarget, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_HWND_RENDER_TARGET_PROPERTIES, D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_HIT_TEST_METRICS, DWRITE_LINE_SPACING_METHOD_UNIFORM, DWRITE_TEXT_RANGE,
    DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, CreateFontW, EndPaint, InvalidateRect, ScreenToClient,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE, FW_NORMAL,
    HFONT, OUT_DEFAULT_PRECIS, PAINTSTRUCT,
};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::Ime::{
    ImmGetContext, ImmReleaseContext, ImmSetCompositionWindow, CFS_POINT, COMPOSITIONFORM,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, SetFocus, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, KillTimer, LoadCursorW, MoveWindow,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetLayeredWindowAttributes,
    SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage,
    BM_GETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    ES_AUTOHSCROLL, GWLP_USERDATA, GWL_EXSTYLE, GWL_STYLE, HTCLIENT, HWND_TOP, IDC_ARROW,
    IDC_IBEAM, LWA_ALPHA, MSG, SWP_FRAMECHANGED, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WM_CHAR,
    WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_DROPFILES, WM_HSCROLL,
    WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_PAINT, WM_RBUTTONDOWN, WM_SETCURSOR,
    WM_SETFOCUS, WM_SETFONT, WM_SIZE, WM_TIMER, WM_VSCROLL, WNDCLASSEXW, WS_BORDER, WS_CHILD,
    WS_EX_LAYERED, WS_OVERLAPPEDWINDOW, WS_TABSTOP,
};

use bundle::{ref_dir, ReferenceBundle};
use doc::{Document, Pos};
use theme::{Rgb, Theme};

const TAB_BAR_H: f32 = 30.0;
const STATUS_BAR_H: f32 = 24.0;
const GUTTER_W: f32 = 58.0;
const SCROLLBAR_W: f32 = 14.0;
const FIND_BAR_H: f32 = 36.0;
const DOCK_W: f32 = 230.0;
const PANEL_H: f32 = 150.0;
const TIMER_CARET: usize = 1;

const ID_CTRL_FIND_EDIT: i32 = 9001;
const ID_CTRL_REPL_EDIT: i32 = 9002;
const ID_CTRL_FIND_PREV: i32 = 9009;
const ID_CTRL_FIND_NEXT: i32 = 9003;
const ID_CTRL_REPL_ONE: i32 = 9004;
const ID_CTRL_REPL_ALL: i32 = 9005;
const ID_CTRL_FIND_CASE: i32 = 9006;
const ID_CTRL_FIND_REGEX: i32 = 9007;
const ID_CTRL_FIND_CLOSE: i32 = 9008;

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn key_down(vk: u16) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn c_color(c: Rgb) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: c.r,
        g: c.g,
        b: c.b,
        a: c.a,
    }
}

fn utf16_len(s: &str) -> u32 {
    s.encode_utf16().count() as u32
}

fn byte_to_utf16(s: &str, byte_idx: usize) -> u32 {
    s[..byte_idx.min(s.len())].encode_utf16().count() as u32
}

fn char_col_to_utf16(s: &str, col: usize) -> u32 {
    s.chars().take(col).map(|c| c.len_utf16() as u32).sum()
}

fn utf16_to_char_col(s: &str, u16_pos: u32) -> usize {
    let mut acc = 0u32;
    let mut chars = 0usize;
    for ch in s.chars() {
        let len = ch.len_utf16() as u32;
        if acc + len > u16_pos {
            break;
        }
        acc += len;
        chars += 1;
    }
    chars
}

struct FindWidgets {
    visible: bool,
    replace_mode: bool,
    goto_mode: bool,
    find_in_files_mode: bool,
    goto_anything_mode: bool,
    git_commit_mode: bool,
    find_edit: HWND,
    repl_edit: HWND,
    btn_prev: HWND,
    btn_next: HWND,
    btn_repl: HWND,
    btn_repl_all: HWND,
    chk_case: HWND,
    chk_regex: HWND,
    btn_close: HWND,
}

impl Default for FindWidgets {
    fn default() -> Self {
        Self {
            visible: false,
            replace_mode: false,
            goto_mode: false,
            find_in_files_mode: false,
            goto_anything_mode: false,
            git_commit_mode: false,
            find_edit: HWND::default(),
            repl_edit: HWND::default(),
            btn_prev: HWND::default(),
            btn_next: HWND::default(),
            btn_repl: HWND::default(),
            btn_repl_all: HWND::default(),
            chk_case: HWND::default(),
            chk_regex: HWND::default(),
            btn_close: HWND::default(),
        }
    }
}

#[derive(Clone, Debug)]
enum GitDockRow {
    Header(String),
    File(git::GitFileStatus),
    Commit(String),
}

struct EditorApp {
    hwnd: HWND,
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: Option<ID2D1HwndRenderTarget>,
    code_fmt: IDWriteTextFormat,
    ui_fmt: IDWriteTextFormat,
    bundle: ReferenceBundle,
    snippets: HashMap<String, Vec<snippets::Snippet>>,
    calltips: HashMap<String, HashMap<String, String>>,
    app_state: state::State,
    theme: Theme,
    tabs: Vec<Document>,
    closed_paths: Vec<String>,
    active: usize,
    zoom: i32,
    dpi: f32,
    line_h: f32,
    caret_visible: bool,
    dragging: bool,
    dragging_sb: bool,
    sb_drag_offset: f32,
    show_guides: bool,
    show_whitespace: bool,
    show_col_marker: bool,
    highlight_sel: bool,
    word_wrap: bool,
    monitor_clip: bool,
    last_clip: String,
    focus_mode: bool,
    fullscreen: bool,
    topmost: bool,
    saved_rect: RECT,
    dock_visible: bool,
    dock_tab: dock::DockTab,
    workspace_dir: Option<PathBuf>,
    expanded_dirs: HashSet<PathBuf>,
    tree_entries: Vec<dock::TreeEntry>,
    dock_scroll: f32,
    panel_visible: bool,
    search_hits: Vec<dock::SearchHit>,
    panel_scroll: f32,
    tab_rects: Vec<(f32, f32, usize)>, // (x0, x1, idx)
    plus_rect: (f32, f32),
    find: FindWidgets,
    ui_font: HFONT,
    git_state: git::GitRepoState,
    git_selected_file: Option<git::GitFileStatus>,
    git_rows: Vec<GitDockRow>,
}

impl EditorApp {
    fn new(hwnd: HWND) -> windows::core::Result<Self> {
        let d2d: ID2D1Factory = unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)? };
        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)? };
        let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
        let rdir = ref_dir();
        let bundle = ReferenceBundle::load(&rdir);
        let (snippets, calltips) = snippets::load_snippets_and_calltips(&rdir);
        let app_state = state::State::load();
        let zoom = app_state.zoom.clamp(-4, 12);

        let theme_name = if !app_state.theme.is_empty() && bundle.theme_files.contains_key(&app_state.theme) {
            app_state.theme.clone()
        } else if bundle.theme_files.contains_key("EverEdit.ini") {
            "EverEdit.ini".to_string()
        } else {
            bundle.theme_names.first().cloned().unwrap_or_default()
        };
        let theme = bundle.load_theme(&theme_name);

        let font_sz = (14.0 + zoom as f32).max(9.0);
        let code_fmt = unsafe {
            dwrite.CreateTextFormat(
                w!("Consolas"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_sz,
                w!("zh-CN"),
            )?
        };
        let ui_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                12.5,
                w!("zh-CN"),
            )?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            if let Ok(ellipsis) = dwrite.CreateEllipsisTrimmingSign(&f) {
                let trim = DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    delimiter: 0,
                    delimiterCount: 0,
                };
                let _ = f.SetTrimming(&trim, &ellipsis);
            }
            f
        };

        let ui_font = unsafe {
            let h = -((12.0 * dpi / 96.0).round() as i32);
            CreateFontW(
                h,
                0,
                0,
                0,
                FW_NORMAL.0 as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET.0 as u32,
                OUT_DEFAULT_PRECIS.0 as u32,
                CLIP_DEFAULT_PRECIS.0 as u32,
                CLEARTYPE_QUALITY.0 as u32,
                (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
                w!("Microsoft YaHei UI"),
            )
        };

        let mut app = Self {
            hwnd,
            d2d,
            dwrite,
            rt: None,
            code_fmt,
            ui_fmt,
            bundle,
            snippets,
            calltips,
            app_state,
            theme,
            tabs: Vec::new(),
            closed_paths: Vec::new(),
            active: 0,
            zoom,
            dpi,
            line_h: (font_sz * 1.48).ceil(),
            caret_visible: true,
            dragging: false,
            dragging_sb: false,
            sb_drag_offset: 0.0,
            show_guides: true,
            show_whitespace: false,
            show_col_marker: false,
            highlight_sel: true,
            word_wrap: true,
            monitor_clip: false,
            last_clip: String::new(),
            focus_mode: false,
            fullscreen: false,
            topmost: false,
            saved_rect: RECT::default(),
            dock_visible: false,
            dock_tab: dock::DockTab::Files,
            workspace_dir: None,
            expanded_dirs: HashSet::new(),
            tree_entries: Vec::new(),
            dock_scroll: 0.0,
            panel_visible: false,
            search_hits: Vec::new(),
            panel_scroll: 0.0,
            tab_rects: Vec::new(),
            plus_rect: (0.0, 0.0),
            find: FindWidgets::default(),
            ui_font,
            git_state: git::GitRepoState::default(),
            git_selected_file: None,
            git_rows: Vec::new(),
        };

        app.init_find_bar();
        app.open_initial_tabs();
        menu::attach_menu(hwnd, &app.bundle.theme_names, &app.bundle.syntax_names);
        app.update_title();
        Ok(app)
    }

    fn init_find_bar(&mut self) {
        unsafe {
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let make = |cls: PCWSTR, text: &str, style: u32, id: i32| -> HWND {
                let w = to_wide(text);
                let h = CreateWindowExW(
                    WINDOW_EX_STYLE::default(),
                    cls,
                    PCWSTR(w.as_ptr()),
                    windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(WS_CHILD.0 | style),
                    0,
                    0,
                    80,
                    24,
                    self.hwnd,
                    windows::Win32::UI::WindowsAndMessaging::HMENU(id as isize as _),
                    hinst,
                    None,
                )
                .unwrap_or_default();
                SendMessageW(h, WM_SETFONT, WPARAM(self.ui_font.0 as usize), LPARAM(1));
                h
            };

            self.find.find_edit = make(w!("EDIT"), "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, ID_CTRL_FIND_EDIT);
            self.find.repl_edit = make(w!("EDIT"), "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, ID_CTRL_REPL_EDIT);
            self.find.btn_prev = make(w!("BUTTON"), "上一个", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, ID_CTRL_FIND_PREV);
            self.find.btn_next = make(w!("BUTTON"), "下一个", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, ID_CTRL_FIND_NEXT);
            self.find.btn_repl = make(w!("BUTTON"), "替换", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, ID_CTRL_REPL_ONE);
            self.find.btn_repl_all = make(w!("BUTTON"), "全部替换", BS_PUSHBUTTON as u32 | WS_TABSTOP.0, ID_CTRL_REPL_ALL);
            self.find.chk_case = make(w!("BUTTON"), "区分大小写", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, ID_CTRL_FIND_CASE);
            self.find.chk_regex = make(w!("BUTTON"), "正则", BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, ID_CTRL_FIND_REGEX);
            self.find.btn_close = make(w!("BUTTON"), "关闭", BS_PUSHBUTTON as u32, ID_CTRL_FIND_CLOSE);
        }
    }

    fn layout_find_bar(&self) {
        let (_, _, w, _) = self.client_dip();
        let scale = self.dpi / 96.0;
        let px = |d: f32| (d * scale).round() as i32;
        let show = |h: HWND, vis: bool| unsafe {
            let _ = ShowWindow(h, if vis { SW_SHOW } else { SW_HIDE });
        };

        if !self.find.visible {
            for h in [
                self.find.find_edit,
                self.find.repl_edit,
                self.find.btn_prev,
                self.find.btn_next,
                self.find.btn_repl,
                self.find.btn_repl_all,
                self.find.chk_case,
                self.find.chk_regex,
                self.find.btn_close,
            ] {
                show(h, false);
            }
            return;
        }

        let y = (if self.focus_mode { 0.0 } else { TAB_BAR_H }) + 6.0;
        let mut x = 10.0;
        let single_input = self.find.goto_mode
            || self.find.find_in_files_mode
            || self.find.goto_anything_mode
            || self.find.git_commit_mode;
        let ew = if self.find.goto_mode {
            140.0
        } else if self.find.git_commit_mode {
            340.0
        } else if single_input {
            280.0
        } else {
            ((w - 570.0) / if self.find.replace_mode { 2.0 } else { 1.0 }).clamp(110.0, 230.0)
        };
        unsafe {
            let _ = MoveWindow(self.find.find_edit, px(x), px(y), px(ew), px(24.0), true);
            show(self.find.find_edit, true);
            x += ew + 6.0;

            if self.find.replace_mode && !single_input {
                let _ = MoveWindow(self.find.repl_edit, px(x), px(y), px(ew), px(24.0), true);
                show(self.find.repl_edit, true);
                x += ew + 6.0;
            } else {
                show(self.find.repl_edit, false);
            }

            if !single_input {
                let _ = MoveWindow(self.find.btn_prev, px(x), px(y), px(62.0), px(24.0), true);
                show(self.find.btn_prev, true);
                x += 66.0;
            } else {
                show(self.find.btn_prev, false);
            }

            let next_txt = if self.find.goto_mode || self.find.goto_anything_mode {
                "跳转"
            } else if self.find.find_in_files_mode {
                "目录查找"
            } else if self.find.git_commit_mode {
                "提交"
            } else {
                "下一个"
            };
            let next_lbl = to_wide(next_txt);
            let _ = SetWindowTextW(self.find.btn_next, PCWSTR(next_lbl.as_ptr()));
            let _ = MoveWindow(self.find.btn_next, px(x), px(y), px(66.0), px(24.0), true);
            show(self.find.btn_next, true);
            x += 72.0;

            if self.find.replace_mode && !single_input {
                let _ = MoveWindow(self.find.btn_repl, px(x), px(y), px(54.0), px(24.0), true);
                show(self.find.btn_repl, true);
                x += 60.0;
                let _ = MoveWindow(self.find.btn_repl_all, px(x), px(y), px(72.0), px(24.0), true);
                show(self.find.btn_repl_all, true);
                x += 78.0;
            } else {
                show(self.find.btn_repl, false);
                show(self.find.btn_repl_all, false);
            }

            if !self.find.goto_mode && !self.find.goto_anything_mode && !self.find.git_commit_mode {
                let _ = MoveWindow(self.find.chk_case, px(x), px(y + 1.0), px(88.0), px(22.0), true);
                show(self.find.chk_case, true);
                x += 92.0;

                if !self.find.find_in_files_mode {
                    let _ = MoveWindow(self.find.chk_regex, px(x), px(y + 1.0), px(58.0), px(22.0), true);
                    show(self.find.chk_regex, true);
                    x += 62.0;
                } else {
                    show(self.find.chk_regex, false);
                }
            } else {
                show(self.find.chk_case, false);
                show(self.find.chk_regex, false);
            }

            let _ = MoveWindow(self.find.btn_close, px(x), px(y), px(48.0), px(24.0), true);
            show(self.find.btn_close, true);
        }
    }

    fn show_find_bar(&mut self, replace: bool) {
        self.find.visible = true;
        self.find.goto_mode = false;
        self.find.find_in_files_mode = false;
        self.find.goto_anything_mode = false;
        self.find.git_commit_mode = false;
        self.find.replace_mode = replace;
        let sel = self.doc().selected_text();
        if !sel.is_empty() && !sel.contains('\n') {
            let w = to_wide(&sel);
            unsafe {
                let _ = SetWindowTextW(self.find.find_edit, PCWSTR(w.as_ptr()));
            }
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn show_goto_bar(&mut self) {
        self.find.visible = true;
        self.find.goto_mode = true;
        self.find.find_in_files_mode = false;
        self.find.goto_anything_mode = false;
        self.find.git_commit_mode = false;
        self.find.replace_mode = false;
        let cur = to_wide(&(self.doc().caret.line + 1).to_string());
        unsafe {
            let _ = SetWindowTextW(self.find.find_edit, PCWSTR(cur.as_ptr()));
            let _ = SendMessageW(self.find.find_edit, 0x00B1, WPARAM(0), LPARAM(-1));
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn show_find_in_files_bar(&mut self) {
        self.find.visible = true;
        self.find.goto_mode = false;
        self.find.find_in_files_mode = true;
        self.find.goto_anything_mode = false;
        self.find.git_commit_mode = false;
        self.find.replace_mode = false;
        let sel = self.doc().selected_text();
        if !sel.is_empty() && !sel.contains('\n') {
            let w = to_wide(&sel);
            unsafe {
                let _ = SetWindowTextW(self.find.find_edit, PCWSTR(w.as_ptr()));
            }
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn show_goto_anything_bar(&mut self) {
        self.find.visible = true;
        self.find.goto_mode = false;
        self.find.find_in_files_mode = false;
        self.find.goto_anything_mode = true;
        self.find.git_commit_mode = false;
        self.find.replace_mode = false;
        unsafe {
            let w = to_wide("");
            let _ = SetWindowTextW(self.find.find_edit, PCWSTR(w.as_ptr()));
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn show_git_commit_bar(&mut self) {
        self.find.visible = true;
        self.find.goto_mode = false;
        self.find.find_in_files_mode = false;
        self.find.goto_anything_mode = false;
        self.find.git_commit_mode = true;
        self.find.replace_mode = false;
        unsafe {
            let w = to_wide("");
            let _ = SetWindowTextW(self.find.find_edit, PCWSTR(w.as_ptr()));
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn hide_find_bar(&mut self) {
        self.find.visible = false;
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.hwnd);
        }
        self.redraw();
    }

    fn widget_text(h: HWND) -> String {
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

    fn find_case(&self) -> bool {
        unsafe { SendMessageW(self.find.chk_case, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
    }

    fn find_regex(&self) -> bool {
        unsafe { SendMessageW(self.find.chk_regex, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 }
    }

    fn open_initial_tabs(&mut self) {
        let cli_files: Vec<String> = std::env::args()
            .skip(1)
            .filter(|a| !a.starts_with('-'))
            .filter(|a| Path::new(a).is_file())
            .collect();
        for p in cli_files {
            self.open_path(&p);
        }
        if self.tabs.is_empty() {
            let mut d = Document::new_empty("未命名 1");
            d.apply_syntax("txt.mac", &self.bundle);
            self.tabs.push(d);
        }
    }

    fn open_path(&mut self, file_path: &str) {
        for (i, t) in self.tabs.iter().enumerate() {
            if t.path.as_deref() == Some(file_path) {
                self.active = i;
                self.update_title();
                self.redraw();
                return;
            }
        }
        let Ok(bytes) = std::fs::read(file_path) else {
            return;
        };
        if bytes.len() > 32 * 1024 * 1024 {
            rfd::MessageDialog::new()
                .set_title("MiniEdit")
                .set_description("文件超过 32MB，暂不支持打开。")
                .set_level(rfd::MessageLevel::Warning)
                .show();
            return;
        }
        let detected = text::detect(&bytes);
        let name = Path::new(file_path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| file_path.to_string());
        if detected.binary {
            let doc = Document::from_binary(&format!("{} [HEX]", name), Some(file_path.to_string()), bytes);
            self.app_state.add_recent(file_path);
            self.tabs.push(doc);
            self.active = self.tabs.len() - 1;
            self.update_title();
            self.redraw();
            return;
        }
        let eol = text::detect_eol(&detected.text);
        let doc = Document::from_text(
            &name,
            Some(file_path.to_string()),
            &detected.text,
            detected.encoding,
            eol,
            &self.bundle,
        );
        self.app_state.add_recent(file_path);
        self.tabs.push(doc);
        self.active = self.tabs.len() - 1;
        self.update_title();
        self.redraw();
    }

    fn save_tab(&mut self, idx: usize, save_as: bool) -> bool {
        let (path_opt, content, encoding, eol, title, syntax_name) = {
            let d = &self.tabs[idx];
            (
                d.path.clone(),
                d.full_text(),
                d.encoding.clone(),
                d.eol.clone(),
                d.title.clone(),
                d.syntax_name.clone(),
            )
        };
        let target = if save_as || path_opt.is_none() {
            let default_name = if let Some(ref p) = path_opt {
                Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| title.clone())
            } else if Path::new(&title).extension().is_some() {
                title.clone()
            } else {
                format!("{}.{}", title, doc::default_ext_for_syntax(&syntax_name))
            };
            let mut dlg = rfd::FileDialog::new()
                .set_title(if save_as { "另存为" } else { "保存文件" })
                .set_file_name(&default_name);
            for (label, exts) in doc::save_filters_for_syntax(&syntax_name) {
                dlg = dlg.add_filter(label, exts);
            }
            if !self.app_state.last_dir.is_empty() {
                dlg = dlg.set_directory(&self.app_state.last_dir);
            }
            let Some(picked) = dlg.save_file() else {
                return false;
            };
            picked.to_string_lossy().into_owned()
        } else {
            path_opt.clone().unwrap()
        };

        let norm = text::normalize_eol(&content, &eol);
        let payload = text::encode(&norm, &encoding);
        if let Some(parent) = Path::new(&target).parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(e) = std::fs::write(&target, &payload) {
            rfd::MessageDialog::new()
                .set_title("保存失败")
                .set_description(&e.to_string())
                .set_level(rfd::MessageLevel::Error)
                .show();
            return false;
        }
        let name = Path::new(&target)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| target.clone());
        self.app_state.add_recent(&target);
        let ext_syn = Path::new(&target)
            .extension()
            .and_then(|e| e.to_str())
            .map(doc::syntax_for_ext);
        let d = &mut self.tabs[idx];
        d.path = Some(target);
        d.title = name;
        d.dirty = false;
        if save_as || path_opt.is_none() {
            if let Some(syn) = ext_syn {
                if syn != d.syntax_name {
                    d.apply_syntax(syn, &self.bundle);
                }
            }
        }
        self.update_title();
        self.redraw();
        true
    }

    fn close_tab(&mut self, idx: usize) -> bool {
        if idx >= self.tabs.len() {
            return true;
        }
        if self.tabs[idx].dirty {
            let ans = rfd::MessageDialog::new()
                .set_title("未保存的更改")
                .set_description(&format!("“{}” 尚未保存，要保存吗？", self.tabs[idx].title))
                .set_buttons(rfd::MessageButtons::YesNoCancel)
                .show();
            match ans {
                rfd::MessageDialogResult::Yes => {
                    if !self.save_tab(idx, false) {
                        return false;
                    }
                }
                rfd::MessageDialogResult::No => {}
                _ => return false,
            }
        }
        if let Some(ref p) = self.tabs[idx].path {
            self.closed_paths.push(p.clone());
            if self.closed_paths.len() > 20 {
                self.closed_paths.remove(0);
            }
        }
        self.tabs.remove(idx);
        if self.tabs.is_empty() {
            let mut d = Document::new_empty("未命名 1");
            d.apply_syntax("txt.mac", &self.bundle);
            self.tabs.push(d);
            self.active = 0;
        } else if self.active >= self.tabs.len() {
            self.active = self.tabs.len() - 1;
        }
        self.update_title();
        self.redraw();
        true
    }

    fn doc(&self) -> &Document {
        &self.tabs[self.active]
    }

    fn doc_mut(&mut self) -> &mut Document {
        &mut self.tabs[self.active]
    }

    fn update_title(&self) {
        let d = self.doc();
        let prefix = if d.dirty { "● " } else { "" };
        let title = format!("{}{} — MiniEdit", prefix, d.title);
        let w = to_wide(&title);
        unsafe {
            let _ = SetWindowTextW(self.hwnd, PCWSTR(w.as_ptr()));
        }
    }

    fn set_zoom(&mut self, next_zoom: i32) {
        self.zoom = next_zoom.clamp(-4, 12);
        self.app_state.zoom = self.zoom;
        self.app_state.save();
        let font_sz = (14.0 + self.zoom as f32).max(9.0);
        self.line_h = (font_sz * 1.48).ceil();
        if let Ok(fmt) = unsafe {
            self.dwrite.CreateTextFormat(
                w!("Consolas"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                font_sz,
                w!("zh-CN"),
            )
        } {
            self.code_fmt = fmt;
        }
        self.ensure_caret_visible();
        self.redraw();
    }

    fn client_dip(&self) -> (f32, f32, f32, f32) {
        let mut rc = RECT::default();
        unsafe {
            let _ = GetClientRect(self.hwnd, &mut rc);
        }
        let scale = (self.dpi / 96.0).max(1.0);
        let w = (rc.right - rc.left) as f32 / scale;
        let h = (rc.bottom - rc.top) as f32 / scale;
        (0.0, 0.0, w.max(100.0), h.max(100.0))
    }

    fn dock_width(&self) -> f32 {
        if self.dock_visible && !self.focus_mode { DOCK_W } else { 0.0 }
    }

    fn panel_height(&self) -> f32 {
        if self.panel_visible && !self.focus_mode { PANEL_H } else { 0.0 }
    }

    fn editor_top(&self) -> f32 {
        (if self.focus_mode { 0.0 } else { TAB_BAR_H })
            + if self.find.visible { FIND_BAR_H } else { 0.0 }
    }

    fn editor_height(&self) -> f32 {
        let (_, _, _, h) = self.client_dip();
        let sb = if self.focus_mode { 0.0 } else { STATUS_BAR_H };
        (h - self.editor_top() - sb - self.panel_height()).max(self.line_h)
    }

    fn refresh_tree(&mut self) {
        if let Some(ref root) = self.workspace_dir {
            self.tree_entries = dock::build_tree(root, &self.expanded_dirs);
        }
    }

    fn git_base_dir(&self) -> PathBuf {
        if let Some(ref w) = self.workspace_dir {
            w.clone()
        } else if let Some(ref p) = self.doc().path {
            Path::new(p).parent().unwrap_or(Path::new(".")).to_path_buf()
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
        }
    }

    fn refresh_git(&mut self) {
        let dir = self.git_base_dir();
        self.git_state = git::load_status(&dir);
        self.git_rows.clear();
        if let Some(ref err) = self.git_state.error {
            self.git_rows.push(GitDockRow::Header(err.clone()));
            return;
        }
        let br = if self.git_state.branch.is_empty() {
            "HEAD".to_string()
        } else {
            self.git_state.branch.clone()
        };
        self.git_rows.push(GitDockRow::Header(format!("⎇ {}  [点击刷新]", br)));
        let conflicts: Vec<_> = self.git_state.files.iter().filter(|f| f.conflict).cloned().collect();
        let staged: Vec<_> = self.git_state.files.iter().filter(|f| f.staged && !f.conflict).cloned().collect();
        let changes: Vec<_> = self.git_state.files.iter().filter(|f| !f.staged && !f.conflict && !f.untracked).cloned().collect();
        let untracked: Vec<_> = self.git_state.files.iter().filter(|f| f.untracked).cloned().collect();
        if !conflicts.is_empty() {
            self.git_rows.push(GitDockRow::Header(format!("冲突 ({})", conflicts.len())));
            for f in conflicts {
                self.git_rows.push(GitDockRow::File(f));
            }
        }
        if !staged.is_empty() {
            self.git_rows.push(GitDockRow::Header(format!("已暂存 ({})", staged.len())));
            for f in staged {
                self.git_rows.push(GitDockRow::File(f));
            }
        }
        if !changes.is_empty() {
            self.git_rows.push(GitDockRow::Header(format!("更改 ({})", changes.len())));
            for f in changes {
                self.git_rows.push(GitDockRow::File(f));
            }
        }
        if !untracked.is_empty() {
            self.git_rows.push(GitDockRow::Header(format!("未跟踪 ({})", untracked.len())));
            for f in untracked {
                self.git_rows.push(GitDockRow::File(f));
            }
        }
        if self.git_state.files.is_empty() {
            self.git_rows.push(GitDockRow::Header("  (工作区干净)".to_string()));
        }
        if !self.git_state.recent_commits.is_empty() {
            self.git_rows.push(GitDockRow::Header("最近提交".to_string()));
            for c in &self.git_state.recent_commits {
                self.git_rows.push(GitDockRow::Commit(c.clone()));
            }
        }
    }

    fn execute_git_commit_from_bar(&mut self, msg: &str) {
        let Some(root) = self.git_state.root.clone().or_else(|| git::find_repo_root(&self.git_base_dir())) else {
            rfd::MessageDialog::new()
                .set_title("Git 提交")
                .set_description("当前目录不是 Git 仓库。")
                .show();
            return;
        };
        match git::commit(&root, msg, false) {
            Ok(out) => {
                self.hide_find_bar();
                self.refresh_git();
                self.redraw();
                let desc = if out.trim().is_empty() { "提交完成。" } else { out.trim() };
                rfd::MessageDialog::new().set_title("Git 提交成功").set_description(desc).show();
            }
            Err(e) => {
                rfd::MessageDialog::new()
                    .set_title("Git 提交失败")
                    .set_description(&e)
                    .set_level(rfd::MessageLevel::Warning)
                    .show();
            }
        }
    }

    fn reload_active_with_encoding(&mut self, enc: &str) {
        let Some(p) = self.doc().path.clone() else {
            rfd::MessageDialog::new()
                .set_title("指定编码加载")
                .set_description("当前文档尚未保存到磁盘，无法重新加载。")
                .show();
            return;
        };
        let Ok(bytes) = std::fs::read(&p) else {
            rfd::MessageDialog::new()
                .set_title("指定编码加载")
                .set_description("无法读取文件。")
                .set_level(rfd::MessageLevel::Error)
                .show();
            return;
        };
        let decoded = text::decode_as(&bytes, enc);
        let eol = text::detect_eol(&decoded);
        let title = self.doc().title.clone();
        let scroll_y = self.doc().scroll_y;
        let mut doc = Document::from_text(&title, Some(p), &decoded, enc, eol, &self.bundle);
        doc.scroll_y = scroll_y;
        self.tabs[self.active] = doc;
        self.update_title();
        self.redraw();
    }

    fn toggle_dark_theme(&mut self) {
        let target = if self.theme.dark {
            let preferred = if !self.app_state.light_theme.is_empty()
                && self.bundle.theme_files.contains_key(&self.app_state.light_theme)
            {
                self.app_state.light_theme.clone()
            } else if self.bundle.theme_files.contains_key("EverEdit.ini") {
                "EverEdit.ini".to_string()
            } else {
                self.bundle.theme_names.first().cloned().unwrap_or_default()
            };
            self.app_state.dark_theme = self.theme.name.clone();
            preferred
        } else {
            let preferred = if !self.app_state.dark_theme.is_empty()
                && self.bundle.theme_files.contains_key(&self.app_state.dark_theme)
            {
                self.app_state.dark_theme.clone()
            } else if self.bundle.theme_files.contains_key("MiniEdit_Dark.ini") {
                "MiniEdit_Dark.ini".to_string()
            } else if self.bundle.theme_files.contains_key("Monokai.ini") {
                "Monokai.ini".to_string()
            } else {
                self.bundle.theme_names.first().cloned().unwrap_or_default()
            };
            self.app_state.light_theme = self.theme.name.clone();
            preferred
        };
        if !target.is_empty() {
            self.theme = self.bundle.load_theme(&target);
            self.app_state.theme = target;
            self.app_state.save();
            self.redraw();
        }
    }

    fn open_diff_dialog(&mut self, opt: diff::DiffOptions) {
        if let Some(other) = rfd::FileDialog::new().set_title("选择要对比的文件").pick_file() {
            if let Ok(bytes) = std::fs::read(&other) {
                let det = text::detect(&bytes);
                let b_lines: Vec<String> = det
                    .text
                    .replace("\r\n", "\n")
                    .split('\n')
                    .map(|s| s.to_string())
                    .collect();
                let d_lines = diff::diff_lines_with_options(&self.doc().lines, &b_lines, &opt);
                let diff_text = d_lines.join("\n");
                let name = format!(
                    "Diff: {} vs {}",
                    self.doc().title,
                    other.file_name().unwrap_or_default().to_string_lossy()
                );
                let mut d = Document::from_text(&name, None, &diff_text, "utf-8", "LF", &self.bundle);
                d.read_only = true;
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                self.update_title();
                self.redraw();
            }
        }
    }

    fn apply_json_transform<F>(&mut self, op: F)
    where
        F: FnOnce(&str) -> Result<String, String>,
    {
        let has_sel = self.doc().has_selection();
        let input = if has_sel {
            self.doc().selected_text()
        } else {
            self.doc().full_text()
        };
        match op(&input) {
            Ok(out) => {
                let now = now_ms();
                if has_sel {
                    let (s, _) = self.doc().selection_range();
                    self.doc_mut().insert_str(&out, now, true);
                    self.doc_mut().anchor = s;
                } else {
                    self.doc_mut().select_all();
                    self.doc_mut().insert_str(&out, now, true);
                    self.doc_mut().move_caret(Pos { line: 0, col: 0 }, false);
                }
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            Err(e) => {
                rfd::MessageDialog::new()
                    .set_title("JSON 工具提示")
                    .set_description(&e)
                    .set_level(rfd::MessageLevel::Warning)
                    .show();
            }
        }
    }

    fn resolve_conflict_action(&mut self, choice: git::ConflictChoice, all: bool) {
        let now = now_ms();
        let lines = self.doc().lines.clone();
        if all {
            let (new_lines, count) = git::resolve_all_conflicts(&lines, choice);
            if count == 0 {
                rfd::MessageDialog::new()
                    .set_title("解决冲突")
                    .set_description("文件中没有检测到 <<< / === / >>> 冲突标记。")
                    .show();
                return;
            }
            let text = new_lines.join("\n");
            self.doc_mut().select_all();
            self.doc_mut().insert_str(&text, now, true);
            self.doc_mut().move_caret(Pos { line: 0, col: 0 }, false);
            self.ensure_caret_visible();
            self.update_title();
            self.redraw();
            rfd::MessageDialog::new()
                .set_title("解决冲突")
                .set_description(&format!("已解决全部 {} 处合并冲突。", count))
                .show();
            return;
        }
        let blocks = git::scan_conflicts(&lines);
        if blocks.is_empty() {
            rfd::MessageDialog::new()
                .set_title("解决冲突")
                .set_description("文件中没有检测到冲突标记。")
                .show();
            return;
        }
        let cur_line = self.doc().caret.line;
        let block = blocks
            .iter()
            .find(|b| cur_line >= b.start && cur_line <= b.end)
            .or_else(|| blocks.iter().find(|b| b.start >= cur_line))
            .unwrap_or(&blocks[0]);
        let target_line = block.start;
        let new_lines = git::resolve_conflict(&lines, block, choice);
        let text = new_lines.join("\n");
        self.doc_mut().select_all();
        self.doc_mut().insert_str(&text, now, true);
        let safe_line = target_line.min(self.doc().lines.len().saturating_sub(1));
        self.doc_mut().move_caret(Pos { line: safe_line, col: 0 }, false);
        self.ensure_caret_visible();
        self.update_title();
        self.redraw();
    }

    fn open_workspace_dialog(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().set_title("选择工作区文件夹").pick_folder() {
            self.workspace_dir = Some(dir);
            self.dock_visible = true;
            self.dock_tab = dock::DockTab::Files;
            self.dock_scroll = 0.0;
            self.refresh_tree();
            self.refresh_git();
            self.redraw();
        }
    }

    fn execute_find_in_files(&mut self, q: &str, cs: bool) {
        let dir = if let Some(ref w) = self.workspace_dir {
            w.clone()
        } else if let Some(ref p) = self.doc().path {
            Path::new(p).parent().unwrap_or(Path::new(".")).to_path_buf()
        } else if let Some(w) = rfd::FileDialog::new().set_title("选择要搜索的文件夹").pick_folder() {
            self.workspace_dir = Some(w.clone());
            w
        } else {
            return;
        };
        self.search_hits = dock::find_in_folder(&dir, q, cs, 500);
        self.panel_visible = true;
        self.panel_scroll = 0.0;
        self.redraw();
    }

    fn execute_find_all_current(&mut self, q: &str, cs: bool) {
        if q.is_empty() {
            return;
        }
        let ql = q.to_lowercase();
        let fname = self.doc().title.clone();
        let path = self.doc().path.clone();
        self.search_hits = self
            .doc()
            .lines
            .iter()
            .enumerate()
            .filter(|(_, l)| if cs { l.contains(q) } else { l.to_lowercase().contains(&ql) })
            .map(|(li, l)| dock::SearchHit {
                path: path.clone(),
                file_name: fname.clone(),
                line: li,
                preview: l.trim().chars().take(90).collect(),
            })
            .collect();
        self.panel_visible = true;
        self.panel_scroll = 0.0;
        self.redraw();
    }

    fn execute_goto_anything(&mut self, q: &str) {
        let t = q.trim();
        if t.is_empty() {
            return;
        }
        if let Some(num_str) = t.strip_prefix(':') {
            if let Ok(line_num) = num_str.trim().parse::<usize>() {
                self.doc_mut().move_caret(Pos { line: line_num.saturating_sub(1), col: 0 }, false);
                self.ensure_caret_visible();
                self.hide_find_bar();
                return;
            }
        }
        let ql = t.to_lowercase();
        if let Some(sym_q) = ql.strip_prefix('@') {
            let items = dock::extract_outline(&self.doc().lines);
            if let Some(hit) = items.into_iter().find(|it| it.label.to_lowercase().contains(sym_q)) {
                self.doc_mut().move_caret(Pos { line: hit.line, col: 0 }, false);
                self.ensure_caret_visible();
                self.hide_find_bar();
                return;
            }
        }
        if let Some(idx) = self.tabs.iter().position(|tab| tab.title.to_lowercase().contains(&ql)) {
            self.active = idx;
            self.update_title();
            self.hide_find_bar();
            return;
        }
        let items = dock::extract_outline(&self.doc().lines);
        if let Some(hit) = items.into_iter().find(|it| it.label.to_lowercase().contains(&ql)) {
            self.doc_mut().move_caret(Pos { line: hit.line, col: 0 }, false);
            self.ensure_caret_visible();
            self.hide_find_bar();
        }
    }

    fn wrap_width(&self) -> f32 {
        if self.word_wrap {
            let (_, _, w, _) = self.client_dip();
            (w - self.dock_width() - GUTTER_W - SCROLLBAR_W - 14.0).max(80.0)
        } else {
            100000.0
        }
    }

    fn total_content_height(&self) -> f32 {
        let vis = self.doc().visible_rows();
        if !self.word_wrap {
            return (vis.len() as f32 * self.line_h).max(self.line_h);
        }
        if vis.len() <= 800 {
            let mut sum = 0.0f32;
            for &li in &vis {
                let lay = self.make_line_layout(&self.doc().lines[li], &[], None);
                sum += self.line_visual_height(lay.as_ref());
            }
            return sum.max(self.line_h);
        }
        let ww = self.wrap_width().max(80.0);
        let approx_chars = (ww / (self.line_h * 0.48)).max(12.0);
        let mut sum = 0.0f32;
        for &li in &vis {
            let len = self.doc().lines[li].chars().count() as f32;
            let lines_est = (len / approx_chars).ceil().max(1.0);
            sum += lines_est * self.line_h;
        }
        sum.max(self.line_h)
    }

    fn vscroll_thumb_rect(&self) -> Option<(f32, f32, f32, f32, f32)> {
        let (_, _, w, _) = self.client_dip();
        let ed_top = self.editor_top();
        let ed_h = self.editor_height();
        let total_h = self.total_content_height();
        if total_h <= ed_h {
            return None;
        }
        let max_scroll = (total_h - ed_h * 0.5).max(1.0);
        let thumb_h = ((ed_h / total_h) * ed_h).clamp(28.0, ed_h);
        let track_span = (ed_h - thumb_h).max(1.0);
        let ratio = (self.doc().scroll_y / max_scroll).clamp(0.0, 1.0);
        let thumb_y = ed_top + ratio * track_span;
        Some((w - SCROLLBAR_W, ed_top, thumb_y, thumb_h, max_scroll))
    }

    fn make_line_layout(
        &self,
        line: &str,
        spans: &[highlight::Span],
        rt: Option<&ID2D1RenderTarget>,
    ) -> Option<IDWriteTextLayout> {
        let wide: Vec<u16> = line.encode_utf16().collect();
        let max_w = self.wrap_width();
        let max_h = if self.word_wrap { 10000.0 } else { self.line_h };
        let layout = unsafe {
            let l = self.dwrite
                .CreateTextLayout(&wide, &self.code_fmt, max_w, max_h)
                .ok()?;
            let _ = l.SetWordWrapping(if self.word_wrap {
                DWRITE_WORD_WRAPPING_WRAP
            } else {
                DWRITE_WORD_WRAPPING_NO_WRAP
            });
            let _ = l.SetLineSpacing(
                DWRITE_LINE_SPACING_METHOD_UNIFORM,
                self.line_h,
                self.line_h * 0.8,
            );
            l
        };
        if let Some(rt) = rt {
            for sp in spans {
                let start = byte_to_utf16(line, sp.start);
                let end = byte_to_utf16(line, sp.end);
                if end <= start {
                    continue;
                }
                let idx = sp.color.clamp(0, 63) as usize;
                let style = self.theme.tokens[idx];
                let range = DWRITE_TEXT_RANGE {
                    startPosition: start,
                    length: end - start,
                };
                if let Some(fg) = style.fg {
                    if let Ok(brush) = unsafe { rt.CreateSolidColorBrush(&c_color(fg), None) } {
                        unsafe {
                            let _ = layout.SetDrawingEffect(&brush, range);
                        }
                    }
                }
                if style.bold {
                    unsafe {
                        let _ = layout.SetFontWeight(DWRITE_FONT_WEIGHT_BOLD, range);
                    }
                }
                if style.italic {
                    unsafe {
                        let _ = layout.SetFontStyle(DWRITE_FONT_STYLE_ITALIC, range);
                    }
                }
            }
        }
        Some(layout)
    }

    fn line_visual_height(&self, layout: Option<&IDWriteTextLayout>) -> f32 {
        if !self.word_wrap {
            return self.line_h;
        }
        if let Some(l) = layout {
            let mut m = Default::default();
            if unsafe { l.GetMetrics(&mut m) }.is_ok() {
                return (m.lineCount.max(1) as f32 * self.line_h).max(m.height);
            }
        }
        self.line_h
    }

    fn caret_xy(&self, line_idx: usize, col: usize) -> (f32, f32) {
        let line = &self.doc().lines[line_idx];
        let u16_pos = char_col_to_utf16(line, col);
        let Some(layout) = self.make_line_layout(line, &[], None) else {
            return (0.0, 0.0);
        };
        let mut x = 0.0f32;
        let mut y = 0.0f32;
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            let _ = layout.HitTestTextPosition(u16_pos, false, &mut x, &mut y, &mut metrics);
        }
        (x, y)
    }

    fn visual_y_of_line(&self, target_line: usize) -> f32 {
        let vis = self.doc().visible_rows();
        let mut y = 0.0f32;
        for &li in &vis {
            if li == target_line {
                break;
            }
            if !self.word_wrap {
                y += self.line_h;
            } else {
                let lay = self.make_line_layout(&self.doc().lines[li], &[], None);
                y += self.line_visual_height(lay.as_ref());
            }
        }
        y
    }

    fn ensure_caret_visible(&mut self) {
        let ed_h = self.editor_height();
        let (_, _, w, _) = self.client_dip();
        let text_w = (w - self.dock_width() - GUTTER_W - 12.0).max(80.0);
        let (cx, c_sub_y) = self.caret_xy(self.doc().caret.line, self.doc().caret.col);
        let cy = self.visual_y_of_line(self.doc().caret.line) + c_sub_y;
        let lh = self.line_h;
        let wrap = self.word_wrap;
        let d = self.doc_mut();
        if cy < d.scroll_y {
            d.scroll_y = cy;
        } else if cy + lh > d.scroll_y + ed_h {
            d.scroll_y = (cy + lh - ed_h).max(0.0);
        }
        if wrap {
            d.scroll_x = 0.0;
        } else if cx < d.scroll_x {
            d.scroll_x = (cx - 24.0).max(0.0);
        } else if cx + 16.0 > d.scroll_x + text_w {
            d.scroll_x = (cx + 24.0 - text_w).max(0.0);
        }
    }

    fn update_ime_pos(&self) {
        let (cx, c_sub_y) = self.caret_xy(self.doc().caret.line, self.doc().caret.col);
        let vy = self.visual_y_of_line(self.doc().caret.line) + c_sub_y;
        let x_dip = self.dock_width() + GUTTER_W + 6.0 + cx - self.doc().scroll_x;
        let y_dip = self.editor_top() + vy - self.doc().scroll_y;
        let scale = self.dpi / 96.0;
        unsafe {
            let himc = ImmGetContext(self.hwnd);
            if !himc.0.is_null() {
                let cf = COMPOSITIONFORM {
                    dwStyle: CFS_POINT,
                    ptCurrentPos: POINT {
                        x: (x_dip * scale) as i32,
                        y: (y_dip * scale) as i32,
                    },
                    rcArea: RECT::default(),
                };
                let _ = ImmSetCompositionWindow(himc, &cf);
                let _ = ImmReleaseContext(self.hwnd, himc);
            }
        }
    }

    fn hit_test_editor(&self, dip_x: f32, dip_y: f32) -> Pos {
        let vis = self.doc().visible_rows();
        let rel_y = (dip_y - self.editor_top() + self.doc().scroll_y).max(0.0);
        let mut cur_y = 0.0f32;
        let mut line_idx = *vis.last().unwrap_or(&0);
        let mut local_y = 0.0f32;
        if !self.word_wrap {
            let v_idx = ((rel_y / self.line_h) as usize).min(vis.len().saturating_sub(1));
            line_idx = *vis.get(v_idx).unwrap_or(&0);
        } else {
            for &li in &vis {
                let lay = self.make_line_layout(&self.doc().lines[li], &[], None);
                let h = self.line_visual_height(lay.as_ref());
                if rel_y < cur_y + h {
                    line_idx = li;
                    local_y = rel_y - cur_y;
                    break;
                }
                cur_y += h;
            }
        }
        let line = &self.doc().lines[line_idx];
        let local_x = (dip_x - self.dock_width() - GUTTER_W - 6.0 + self.doc().scroll_x).max(0.0);
        let Some(layout) = self.make_line_layout(line, &[], None) else {
            return Pos { line: line_idx, col: 0 };
        };
        let mut is_trailing = windows::Win32::Foundation::BOOL(0);
        let mut is_inside = windows::Win32::Foundation::BOOL(0);
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        unsafe {
            let _ = layout.HitTestPoint(local_x, local_y, &mut is_trailing, &mut is_inside, &mut metrics);
        }
        let u16_pos = metrics.textPosition + if is_trailing.as_bool() { 1 } else { 0 };
        Pos {
            line: line_idx,
            col: utf16_to_char_col(line, u16_pos),
        }
    }

    fn redraw(&self) {
        unsafe {
            let _ = InvalidateRect(self.hwnd, None, false);
        }
    }

    fn ensure_rt(&mut self) -> windows::core::Result<ID2D1HwndRenderTarget> {
        if self.rt.is_none() {
            let mut rc = RECT::default();
            unsafe { GetClientRect(self.hwnd, &mut rc)? };
            let size = D2D_SIZE_U {
                width: (rc.right - rc.left).max(1) as u32,
                height: (rc.bottom - rc.top).max(1) as u32,
            };
            let rt_props = D2D1_RENDER_TARGET_PROPERTIES {
                dpiX: self.dpi,
                dpiY: self.dpi,
                ..Default::default()
            };
            let hwnd_props = D2D1_HWND_RENDER_TARGET_PROPERTIES {
                hwnd: self.hwnd,
                pixelSize: size,
                presentOptions: D2D1_PRESENT_OPTIONS_NONE,
            };
            let rt = unsafe { self.d2d.CreateHwndRenderTarget(&rt_props, &hwnd_props)? };
            unsafe {
                let r: ID2D1RenderTarget = rt.cast().unwrap();
                r.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE);
            }
            self.rt = Some(rt);
        }
        Ok(self.rt.as_ref().unwrap().clone())
    }

    fn paint(&mut self) {
        let Ok(hwnd_rt) = self.ensure_rt() else {
            return;
        };
        let rt: ID2D1RenderTarget = hwnd_rt.cast().unwrap();
        let (_, _, w, h) = self.client_dip();
        let dock_w = self.dock_width();
        let panel_h = self.panel_height();
        let ed_top = self.editor_top();
        let sb_h = if self.focus_mode { 0.0 } else { STATUS_BAR_H };
        let ed_bottom = (h - sb_h - panel_h).max(ed_top);

        let vis = self.doc().visible_rows();
        let fold_starts: HashMap<usize, bool> = self
            .doc()
            .fold_list
            .iter()
            .map(|r| (r.start, self.doc().collapsed.contains(&r.start)))
            .collect();
        let brace_match = self.doc().find_matching_brace();

        let (sel_start, sel_end) = self.doc().selection_range();
        let has_sel = self.doc().has_selection();
        let sel_word = if self.highlight_sel {
            if has_sel {
                let s = self.doc().selected_text();
                if !s.is_empty() && !s.contains('\n') && s.len() <= 64 { Some(s) } else { None }
            } else {
                self.doc().word_at(self.doc().caret).map(|(_, _, w)| w)
            }
        } else {
            None
        };
        let scroll_y = self.doc().scroll_y;
        let scroll_x = self.doc().scroll_x;
        let caret = self.doc().caret;

        // 预先构建可见行布局（支持自动换行高度累加）
        let mut line_layouts = Vec::new();
        let mut cur_y = 0.0f32;
        let view_h = (ed_bottom - ed_top).max(self.line_h);
        for &li in &vis {
            if !self.word_wrap && cur_y + self.line_h < scroll_y {
                cur_y += self.line_h;
                continue;
            }
            let line = &self.tabs[self.active].lines[li];
            let spans = self.tabs[self.active]
                .spans
                .get(li)
                .map(|v| v.as_slice())
                .unwrap_or(&[]);
            let layout = self.make_line_layout(line, spans, Some(&rt));
            let row_h = self.line_visual_height(layout.as_ref());
            if cur_y + row_h >= scroll_y {
                line_layouts.push((cur_y, row_h, li, layout));
            }
            cur_y += row_h;
            if cur_y > scroll_y + view_h + self.line_h {
                break;
            }
        }

        unsafe {
            let aa = if self.theme.dark && self.app_state.grayscale_aa {
                D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE
            } else {
                D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE
            };
            rt.SetTextAntialiasMode(aa);
            rt.BeginDraw();
            rt.Clear(Some(&c_color(self.theme.bg)));

            let mk_brush = |c: Rgb| -> Option<ID2D1SolidColorBrush> {
                rt.CreateSolidColorBrush(&c_color(c), None).ok()
            };

            let b_fg = mk_brush(self.theme.fg);
            let b_gutter_bg = mk_brush(self.theme.gutter_bg);
            let b_gutter_fg = mk_brush(self.theme.gutter_fg);
            let b_active = mk_brush(self.theme.active_line);
            let b_sel = mk_brush(self.theme.sel_bg);
            let b_caret = mk_brush(self.theme.caret);
            let b_chrome = mk_brush(self.theme.chrome_bg);
            let b_border = mk_brush(self.theme.chrome_border);
            let b_tab_active = mk_brush(self.theme.tab_active_bg);
            let b_guide = mk_brush(self.theme.guide);
            let b_bookmark = mk_brush(Rgb { r: 0.23, g: 0.56, b: 0.96, a: 1.0 });
            let b_brace = mk_brush(self.theme.found.with_alpha(0.18));

            // 1. 编辑器区（带裁剪）
            rt.PushAxisAlignedClip(
                &D2D_RECT_F {
                    left: dock_w,
                    top: ed_top,
                    right: w,
                    bottom: ed_bottom,
                },
                Default::default(),
            );

            if let Some(ref bg_g) = b_gutter_bg {
                rt.FillRectangle(
                    &D2D_RECT_F {
                        left: dock_w,
                        top: ed_top,
                        right: dock_w + GUTTER_W,
                        bottom: ed_bottom,
                    },
                    bg_g,
                );
            }

            for (vy, row_h, li, layout_opt) in &line_layouts {
                let y = ed_top + *vy - scroll_y;

                if *li == caret.line {
                    if let Some(ref br) = b_active {
                        rt.FillRectangle(
                            &D2D_RECT_F {
                                left: dock_w + GUTTER_W,
                                top: y,
                                right: w,
                                bottom: y + *row_h,
                            },
                            br,
                        );
                    }
                }

                // 行号、书签与折叠图标
                if let Some(ref gf) = b_gutter_fg {
                    if self.tabs[self.active].bookmarks.contains(li) {
                        if let Some(ref bm) = b_bookmark {
                            rt.FillRectangle(
                                &D2D_RECT_F {
                                    left: dock_w + 2.0,
                                    top: y + 4.0,
                                    right: dock_w + 6.0,
                                    bottom: y + self.line_h - 4.0,
                                },
                                bm,
                            );
                        }
                    }
                    let lnum = format!("{:>4}", li + 1);
                    let lw = to_wide(&lnum);
                    rt.DrawText(
                        &lw[..lw.len() - 1],
                        &self.ui_fmt,
                        &D2D_RECT_F {
                            left: dock_w + 4.0,
                            top: y + 1.0,
                            right: dock_w + GUTTER_W - 18.0,
                            bottom: y + self.line_h,
                        },
                        gf,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        Default::default(),
                    );
                    if let Some(&is_collapsed) = fold_starts.get(li) {
                        let arrow = if is_collapsed { "▸" } else { "▾" };
                        let aw = to_wide(arrow);
                        rt.DrawText(
                            &aw[..aw.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F {
                                left: dock_w + GUTTER_W - 15.0,
                                top: y + 1.0,
                                right: dock_w + GUTTER_W - 2.0,
                                bottom: y + self.line_h,
                            },
                            gf,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                    }
                }

                // 选区背景（支持自动换行后的多视觉行精确高亮）
                if has_sel && *li >= sel_start.line && *li <= sel_end.line {
                    if let (Some(ref layout), Some(ref sb)) = (layout_opt, &b_sel) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        let c0 = if *li == sel_start.line { sel_start.col } else { 0 };
                        let c1 = if *li == sel_end.line {
                            sel_end.col
                        } else {
                            line_str.chars().count()
                        };
                        let u0 = char_col_to_utf16(line_str, c0);
                        let u1 = char_col_to_utf16(line_str, c1);
                        if u1 > u0 {
                            let mut metrics_buf = vec![DWRITE_HIT_TEST_METRICS::default(); 32];
                            let mut actual = 0u32;
                            let _ = layout.HitTestTextRange(u0, u1 - u0, 0.0, 0.0, Some(&mut metrics_buf), &mut actual);
                            for m in metrics_buf.iter().take(actual as usize) {
                                rt.FillRectangle(
                                    &D2D_RECT_F {
                                        left: (dock_w + GUTTER_W + 6.0 + m.left - scroll_x).max(dock_w + GUTTER_W),
                                        top: y + m.top,
                                        right: (dock_w + GUTTER_W + 6.0 + m.left + m.width - scroll_x).max(dock_w + GUTTER_W),
                                        bottom: y + m.top + m.height,
                                    },
                                    sb,
                                );
                            }
                        } else if *li != sel_end.line {
                            rt.FillRectangle(
                                &D2D_RECT_F {
                                    left: dock_w + GUTTER_W + 6.0,
                                    top: y,
                                    right: dock_w + GUTTER_W + 14.0,
                                    bottom: y + self.line_h,
                                },
                                sb,
                            );
                        }
                    }
                }

                // 缩进参考线 & 匹配括号高亮
                if self.show_guides {
                    if let (Some(ref layout), Some(ref gb)) = (layout_opt, &b_guide) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        let indent_cols: usize = line_str
                            .chars()
                            .take_while(|c| *c == ' ' || *c == '\t')
                            .map(|c| if c == '\t' { 4 } else { 1 })
                            .sum();
                        for step in (4..=indent_cols).step_by(4) {
                            let mut gx = 0.0f32;
                            let mut gy = 0.0f32;
                            let mut m = DWRITE_HIT_TEST_METRICS::default();
                            if step <= line_str.chars().count() {
                                let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, step - 4), false, &mut gx, &mut gy, &mut m);
                                let draw_gx = dock_w + GUTTER_W + 6.0 + gx - scroll_x;
                                if draw_gx >= dock_w + GUTTER_W {
                                    rt.DrawLine(
                                        D2D_POINT_2F { x: draw_gx, y },
                                        D2D_POINT_2F { x: draw_gx, y: y + self.line_h },
                                        gb,
                                        1.0,
                                        None,
                                    );
                                }
                            }
                        }
                    }
                }
                if let Some((b1, b2)) = brace_match {
                    if let (Some(ref layout), Some(ref bb)) = (layout_opt, &b_brace) {
                        for bp in [b1, b2] {
                            if bp.line == *li {
                                let line_str = &self.tabs[self.active].lines[*li];
                                let mut bx0 = 0.0f32;
                                let mut bx1 = 0.0f32;
                                let mut dy = 0.0f32;
                                let mut m = DWRITE_HIT_TEST_METRICS::default();
                                let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, bp.col), false, &mut bx0, &mut dy, &mut m);
                                let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, bp.col + 1), false, &mut bx1, &mut dy, &mut m);
                                if bx1 > bx0 {
                                    rt.FillRectangle(
                                        &D2D_RECT_F {
                                            left: (dock_w + GUTTER_W + 6.0 + bx0 - scroll_x).max(dock_w + GUTTER_W),
                                            top: y + 1.0,
                                            right: (dock_w + GUTTER_W + 6.0 + bx1 - scroll_x).max(dock_w + GUTTER_W),
                                            bottom: y + self.line_h - 1.0,
                                        },
                                        bb,
                                    );
                                }
                            }
                        }
                    }
                }

                // 选中词全篇高亮
                if let Some(ref sw) = sel_word {
                    if let (Some(ref layout), Some(ref bb)) = (layout_opt, &b_brace) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        let mut pos = 0usize;
                        while let Some(found) = line_str[pos..].find(sw.as_str()) {
                            let bs = pos + found;
                            let be = bs + sw.len();
                            let c0 = line_str[..bs].chars().count();
                            let c1 = line_str[..be].chars().count();
                            let mut hx0 = 0.0f32;
                            let mut hx1 = 0.0f32;
                            let mut dy = 0.0f32;
                            let mut m = DWRITE_HIT_TEST_METRICS::default();
                            let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, c0), false, &mut hx0, &mut dy, &mut m);
                            let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, c1), false, &mut hx1, &mut dy, &mut m);
                            if hx1 > hx0 {
                                rt.FillRectangle(
                                    &D2D_RECT_F {
                                        left: (dock_w + GUTTER_W + 6.0 + hx0 - scroll_x).max(dock_w + GUTTER_W),
                                        top: y + 1.0,
                                        right: (dock_w + GUTTER_W + 6.0 + hx1 - scroll_x).max(dock_w + GUTTER_W),
                                        bottom: y + self.line_h - 1.0,
                                    },
                                    bb,
                                );
                            }
                            pos = be;
                        }
                    }
                }

                // 文本绘制
                if let (Some(ref layout), Some(ref fg)) = (layout_opt, &b_fg) {
                    rt.DrawTextLayout(
                        D2D_POINT_2F {
                            x: dock_w + GUTTER_W + 6.0 - scroll_x,
                            y,
                        },
                        layout,
                        fg,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    );
                }

                // 空白符与行尾符可视化
                if self.show_whitespace {
                    if let (Some(ref layout), Some(ref gb)) = (layout_opt, &b_gutter_fg) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        for (ci, ch) in line_str.chars().enumerate() {
                            if ch == ' ' || ch == '\t' {
                                let mut wx = 0.0f32;
                                let mut wy = 0.0f32;
                                let mut m = DWRITE_HIT_TEST_METRICS::default();
                                let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, ci), false, &mut wx, &mut wy, &mut m);
                                let gx = dock_w + GUTTER_W + 6.0 + wx - scroll_x;
                                if gx >= dock_w + GUTTER_W {
                                    let sym = to_wide(if ch == ' ' { "·" } else { "→" });
                                    rt.DrawText(&sym[..sym.len() - 1], &self.code_fmt, &D2D_RECT_F { left: gx, top: y, right: gx + 16.0, bottom: y + self.line_h }, gb, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                                }
                            }
                        }
                        let mut ex = 0.0f32;
                        let mut ey = 0.0f32;
                        let mut m = DWRITE_HIT_TEST_METRICS::default();
                        let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, line_str.chars().count()), false, &mut ex, &mut ey, &mut m);
                        let gx = dock_w + GUTTER_W + 6.0 + ex - scroll_x;
                        if gx >= dock_w + GUTTER_W {
                            let sym = to_wide("↵");
                            rt.DrawText(&sym[..sym.len() - 1], &self.code_fmt, &D2D_RECT_F { left: gx, top: y, right: gx + 16.0, bottom: y + self.line_h }, gb, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                    }
                }

                // 光标（主光标 + 多光标）
                let is_extra = self.tabs[self.active].extra_carets.iter().any(|p| p.line == *li);
                if (*li == caret.line || is_extra) && self.caret_visible {
                    if let (Some(ref layout), Some(ref cb)) = (layout_opt, &b_caret) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        let mut cols = Vec::new();
                        if *li == caret.line {
                            cols.push(caret.col);
                        }
                        for ec in &self.tabs[self.active].extra_carets {
                            if ec.line == *li {
                                cols.push(ec.col);
                            }
                        }
                        for c_col in cols {
                            let mut cx = 0.0f32;
                            let mut cy = 0.0f32;
                            let mut m = DWRITE_HIT_TEST_METRICS::default();
                            let _ = layout.HitTestTextPosition(
                                char_col_to_utf16(line_str, c_col),
                                false,
                                &mut cx,
                                &mut cy,
                                &mut m,
                            );
                            let draw_x = dock_w + GUTTER_W + 6.0 + cx - scroll_x;
                            if draw_x >= dock_w + GUTTER_W {
                                rt.FillRectangle(
                                    &D2D_RECT_F {
                                        left: draw_x,
                                        top: y + cy + 1.0,
                                        right: draw_x + 1.8,
                                        bottom: y + cy + self.line_h - 1.0,
                                    },
                                    cb,
                                );
                            }
                        }
                    }
                }
            }
            if self.show_col_marker {
                if let Some(ref gb) = b_guide {
                    if let Some(ref tl) = self.make_line_layout(&" ".repeat(80), &[], None) {
                        let mut mx = 0.0f32;
                        let mut my = 0.0f32;
                        let mut m = DWRITE_HIT_TEST_METRICS::default();
                        let _ = tl.HitTestTextPosition(80, false, &mut mx, &mut my, &mut m);
                        let draw_mx = dock_w + GUTTER_W + 6.0 + mx - scroll_x;
                        if draw_mx >= dock_w + GUTTER_W && draw_mx < w {
                            rt.DrawLine(D2D_POINT_2F { x: draw_mx, y: ed_top }, D2D_POINT_2F { x: draw_mx, y: ed_bottom }, gb, 1.0, None);
                        }
                    }
                }
            }
            rt.PopAxisAlignedClip();

            // 1.2 右侧垂直滚动条
            if let Some((sb_x, sb_top, thumb_y, thumb_h, _)) = self.vscroll_thumb_rect() {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: sb_x, top: sb_top, right: w, bottom: ed_bottom },
                        ch,
                    );
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: sb_x, y: sb_top }, D2D_POINT_2F { x: sb_x, y: ed_bottom }, bd, 1.0, None);
                }
                let thumb_color = if self.theme.dark {
                    Rgb { r: 0.45, g: 0.46, b: 0.49, a: 0.75 }
                } else {
                    Rgb { r: 0.62, g: 0.64, b: 0.68, a: 0.75 }
                };
                if let Some(ref tb) = mk_brush(thumb_color) {
                    rt.FillRectangle(
                        &D2D_RECT_F {
                            left: sb_x + 2.5,
                            top: thumb_y + 1.0,
                            right: w - 2.5,
                            bottom: thumb_y + thumb_h - 1.0,
                        },
                        tb,
                    );
                }
            }

            // 1.5 停靠侧栏绘制
            if dock_w > 0.0 {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: 0.0, top: ed_top, right: dock_w, bottom: ed_bottom },
                        ch,
                    );
                }
                rt.PushAxisAlignedClip(
                    &D2D_RECT_F { left: 0.0, top: ed_top, right: dock_w, bottom: ed_bottom },
                    Default::default(),
                );
                let labels = [
                    ("文件", dock::DockTab::Files),
                    ("打开", dock::DockTab::OpenTabs),
                    ("大纲", dock::DockTab::Outline),
                    ("书签", dock::DockTab::Bookmarks),
                    ("片段", dock::DockTab::Snippets),
                    ("Git", dock::DockTab::Git),
                ];
                let bw = dock_w / 6.0;
                for (i, (lbl, kind)) in labels.iter().enumerate() {
                    let bx = i as f32 * bw;
                    if self.dock_tab == *kind {
                        if let Some(ref ta) = b_tab_active {
                            rt.FillRectangle(&D2D_RECT_F { left: bx, top: ed_top, right: bx + bw, bottom: ed_top + 26.0 }, ta);
                        }
                    }
                    if let Some(ref fg) = b_fg {
                        let wlbl = to_wide(lbl);
                        rt.DrawText(
                            &wlbl[..wlbl.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F { left: bx + 4.0, top: ed_top + 4.0, right: bx + bw - 2.0, bottom: ed_top + 24.0 },
                            fg,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                    }
                }
                let list_top = ed_top + 28.0;
                let row_h = 22.0f32;
                let skip = (self.dock_scroll / row_h).floor().max(0.0) as usize;
                let mut rows_txt: Vec<String> = Vec::new();
                match self.dock_tab {
                    dock::DockTab::Files => {
                        if self.tree_entries.is_empty() {
                            rows_txt.push("  (点文件->打开文件夹)".into());
                        } else {
                            for e in &self.tree_entries {
                                let pad = "  ".repeat(e.depth);
                                let icon = if e.is_dir { if e.expanded { "▾ " } else { "▸ " } } else { "  " };
                                rows_txt.push(format!("{}{}{}", pad, icon, e.name));
                            }
                        }
                    }
                    dock::DockTab::OpenTabs => {
                        for t in &self.tabs {
                            rows_txt.push(format!("{}{}", if t.dirty { "● " } else { "  " }, t.title));
                        }
                    }
                    dock::DockTab::Outline => {
                        for it in dock::extract_outline(&self.doc().lines) {
                            rows_txt.push(format!("L{}: {}", it.line + 1, it.label));
                        }
                    }
                    dock::DockTab::Bookmarks => {
                        let mut bms: Vec<usize> = self.doc().bookmarks.iter().copied().collect();
                        bms.sort_unstable();
                        for l in bms {
                            let pre: String = self.doc().lines.get(l).map(|s| s.trim()).unwrap_or("").chars().take(26).collect();
                            rows_txt.push(format!("L{}: {}", l + 1, pre));
                        }
                    }
                    dock::DockTab::Snippets => {
                        let key = snippets::snippet_key_for_syntax(&self.doc().syntax_name);
                        if let Some(list) = self.snippets.get(key) {
                            for sn in list {
                                rows_txt.push(format!("{} [{}]", sn.title, sn.trigger));
                            }
                        }
                    }
                    dock::DockTab::Git => {
                        for r in &self.git_rows {
                            match r {
                                GitDockRow::Header(h) => rows_txt.push(h.clone()),
                                GitDockRow::File(f) => {
                                    let tag = if f.conflict {
                                        "!"
                                    } else if f.staged {
                                        "S"
                                    } else if f.untracked {
                                        "?"
                                    } else {
                                        &f.status
                                    };
                                    rows_txt.push(format!("  [{}] {}", tag, f.path));
                                }
                                GitDockRow::Commit(c) => rows_txt.push(format!("  • {}", c)),
                            }
                        }
                    }
                }
                if let Some(ref fg) = b_fg {
                    for (idx, txt) in rows_txt.iter().skip(skip).enumerate() {
                        let ry = list_top + idx as f32 * row_h;
                        if ry > ed_bottom {
                            break;
                        }
                        let wt = to_wide(txt);
                        rt.DrawText(
                            &wt[..wt.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F { left: 8.0, top: ry + 2.0, right: dock_w - 6.0, bottom: ry + row_h },
                            fg,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                    }
                }
                rt.PopAxisAlignedClip();
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: dock_w, y: ed_top }, D2D_POINT_2F { x: dock_w, y: ed_bottom }, bd, 1.0, None);
                }
            }

            // 1.2 右侧垂直滚动条（独立于停靠侧栏，始终可见）
            if let Some((sb_x, sb_top, thumb_y, thumb_h, _)) = self.vscroll_thumb_rect() {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: sb_x, top: sb_top, right: w, bottom: ed_bottom },
                        ch,
                    );
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: sb_x, y: sb_top }, D2D_POINT_2F { x: sb_x, y: ed_bottom }, bd, 1.0, None);
                }
                let thumb_color = if self.theme.dark {
                    Rgb { r: 0.45, g: 0.46, b: 0.49, a: 0.75 }
                } else {
                    Rgb { r: 0.62, g: 0.64, b: 0.68, a: 0.75 }
                };
                if let Some(ref tb) = mk_brush(thumb_color) {
                    rt.FillRectangle(
                        &D2D_RECT_F {
                            left: sb_x + 2.5,
                            top: thumb_y + 1.0,
                            right: w - 2.5,
                            bottom: thumb_y + thumb_h - 1.0,
                        },
                        tb,
                    );
                }
            }

            // 1.8 底部结果面板绘制
            if panel_h > 0.0 {
                let p_top = ed_bottom;
                let p_bot = (h - sb_h).max(p_top);
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: p_top, right: w, bottom: p_bot }, ch);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: p_top }, D2D_POINT_2F { x: w, y: p_top }, bd, 1.0, None);
                }
                if let Some(ref fg) = b_fg {
                    let hdr = format!("搜索结果（{} 条）                                    [关闭 ×]", self.search_hits.len());
                    let hw = to_wide(&hdr);
                    rt.DrawText(
                        &hw[..hw.len() - 1],
                        &self.ui_fmt,
                        &D2D_RECT_F { left: 10.0, top: p_top + 4.0, right: w - 10.0, bottom: p_top + 24.0 },
                        fg,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        Default::default(),
                    );
                    let row_h = 20.0f32;
                    let skip = (self.panel_scroll / row_h).floor().max(0.0) as usize;
                    for (idx, hit) in self.search_hits.iter().skip(skip).enumerate() {
                        let ry = p_top + 26.0 + idx as f32 * row_h;
                        if ry > p_bot {
                            break;
                        }
                        let line_txt = format!("{}:{}: {}", hit.file_name, hit.line + 1, hit.preview);
                        let lw = to_wide(&line_txt);
                        rt.DrawText(
                            &lw[..lw.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F { left: 12.0, top: ry + 1.0, right: w - 12.0, bottom: ry + row_h },
                            fg,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                    }
                }
            }

            // 2. 顶部标签栏
            if let Some(ref ch) = b_chrome {
                rt.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: 0.0,
                        right: w,
                        bottom: TAB_BAR_H,
                    },
                    ch,
                );
            }
            self.tab_rects.clear();
            let mut tx = 4.0f32;
            for (idx, t) in self.tabs.iter().enumerate() {
                let title_txt = format!("{}{}", if t.dirty { "● " } else { "" }, t.title);
                let title_w16: Vec<u16> = title_txt.encode_utf16().collect();
                let mut text_w = title_txt.chars().count() as f32 * 8.0;
                if let Ok(tl) = self.dwrite.CreateTextLayout(&title_w16, &self.ui_fmt, 400.0, TAB_BAR_H) {
                    let mut tm = Default::default();
                    if tl.GetMetrics(&mut tm).is_ok() {
                        text_w = tm.widthIncludingTrailingWhitespace;
                    }
                }
                let tw = (text_w + 40.0).clamp(84.0, 210.0);
                if idx == self.active {
                    if let Some(ref ta) = b_tab_active {
                        rt.FillRectangle(
                            &D2D_RECT_F {
                                left: tx,
                                top: 2.0,
                                right: tx + tw,
                                bottom: TAB_BAR_H,
                            },
                            ta,
                        );
                    }
                }
                if let Some(ref fg) = b_fg {
                    let lw = to_wide(&title_txt);
                    rt.DrawText(
                        &lw[..lw.len() - 1],
                        &self.ui_fmt,
                        &D2D_RECT_F {
                            left: tx + 10.0,
                            top: 6.0,
                            right: tx + tw - 24.0,
                            bottom: TAB_BAR_H - 2.0,
                        },
                        fg,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        Default::default(),
                    );
                    let xw = to_wide("×");
                    rt.DrawText(
                        &xw[..xw.len() - 1],
                        &self.ui_fmt,
                        &D2D_RECT_F {
                            left: tx + tw - 18.0,
                            top: 5.5,
                            right: tx + tw - 4.0,
                            bottom: TAB_BAR_H - 2.0,
                        },
                        fg,
                        D2D1_DRAW_TEXT_OPTIONS_CLIP,
                        Default::default(),
                    );
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(
                        D2D_POINT_2F { x: tx + tw, y: 5.0 },
                        D2D_POINT_2F { x: tx + tw, y: TAB_BAR_H - 5.0 },
                        bd,
                        1.0,
                        None,
                    );
                }
                self.tab_rects.push((tx, tx + tw, idx));
                tx += tw + 2.0;
            }
            self.plus_rect = (tx + 2.0, tx + 28.0);
            if let Some(ref fg) = b_fg {
                let pw = to_wide("+");
                rt.DrawText(
                    &pw[..pw.len() - 1],
                    &self.ui_fmt,
                    &D2D_RECT_F {
                        left: tx + 9.0,
                        top: 5.0,
                        right: tx + 28.0,
                        bottom: TAB_BAR_H - 2.0,
                    },
                    fg,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    Default::default(),
                );
            }

            // 查找栏底色
            if self.find.visible {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F {
                            left: 0.0,
                            top: TAB_BAR_H,
                            right: w,
                            bottom: TAB_BAR_H + FIND_BAR_H,
                        },
                        ch,
                    );
                }
            }

            // 3. 底部状态栏
            if !self.focus_mode {
            let st_top = (h - STATUS_BAR_H).max(0.0);
            if let Some(ref ch) = b_chrome {
                rt.FillRectangle(
                    &D2D_RECT_F {
                        left: 0.0,
                        top: st_top,
                        right: w,
                        bottom: h,
                    },
                    ch,
                );
            }
            if let Some(ref bd) = b_border {
                rt.DrawLine(
                    D2D_POINT_2F { x: 0.0, y: st_top },
                    D2D_POINT_2F { x: w, y: st_top },
                    bd,
                    1.0,
                    None,
                );
                rt.DrawLine(
                    D2D_POINT_2F { x: 0.0, y: TAB_BAR_H },
                    D2D_POINT_2F { x: w, y: TAB_BAR_H },
                    bd,
                    1.0,
                    None,
                );
            }
            if let Some(ref fg) = b_fg {
                let d = self.doc();
                let syn = d.syntax_name.strip_suffix(".mac").unwrap_or(&d.syntax_name);
                let th = menu::theme_display_name(&self.theme.name);
                let tip = d
                    .word_at(d.caret)
                    .and_then(|(_, _, w)| {
                        let k = snippets::snippet_key_for_syntax(&d.syntax_name);
                        self.calltips.get(k).and_then(|m| m.get(&w.to_lowercase()))
                    })
                    .map(|sig| format!("   |   提示: {}", sig))
                    .unwrap_or_default();
                let sel_info = match d.selection_stats() {
                    Some((chars, lines)) if lines > 1 => {
                        format!("（已选 {} 字符, {} 行）", chars, lines)
                    }
                    Some((chars, _)) => format!("（已选 {} 字符）", chars),
                    None => String::new(),
                };
                let status = format!(
                    "行 {}, 列 {}{}   |   {}   |   {}   |   语法: {}   |   主题: {}   |   字号: {}px{}",
                    d.caret.line + 1,
                    d.caret.col + 1,
                    sel_info,
                    text::label(&d.encoding),
                    d.eol,
                    syn,
                    th,
                    (14 + self.zoom).max(9),
                    tip
                );
                let sw = to_wide(&status);
                rt.DrawText(
                    &sw[..sw.len() - 1],
                    &self.ui_fmt,
                    &D2D_RECT_F {
                        left: 10.0,
                        top: st_top + 4.0,
                        right: w - 10.0,
                        bottom: h - 2.0,
                    },
                    fg,
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    Default::default(),
                );
            }
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    fn handle_command(&mut self, id: usize) {
        let now = now_ms();
        match id {
            menu::ID_FILE_NEW => {
                let n = self.tabs.len() + 1;
                let mut d = Document::new_empty(&format!("未命名 {}", n));
                d.apply_syntax("txt.mac", &self.bundle);
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                self.update_title();
                self.redraw();
            }
            menu::ID_FILE_OPEN_WORKSPACE => {
                self.open_workspace_dialog();
            }
            menu::ID_FILE_OPEN => {
                let mut dlg = rfd::FileDialog::new().set_title("打开文件");
                if !self.app_state.last_dir.is_empty() {
                    dlg = dlg.set_directory(&self.app_state.last_dir);
                }
                if let Some(files) = dlg.pick_files() {
                    for p in files {
                        if let Some(s) = p.to_str() {
                            self.open_path(s);
                        }
                    }
                }
            }
            menu::ID_FILE_REOPEN_CLOSED => {
                if let Some(p) = self.closed_paths.pop() {
                    self.open_path(&p);
                }
            }
            menu::ID_FILE_SAVE => {
                self.save_tab(self.active, false);
            }
            menu::ID_FILE_SAVE_AS => {
                self.save_tab(self.active, true);
            }
            menu::ID_FILE_SAVE_ALL => {
                for i in 0..self.tabs.len() {
                    if self.tabs[i].dirty {
                        self.save_tab(i, false);
                    }
                }
            }
            menu::ID_FILE_COPY_PATH => {
                if let Some(p) = self.doc().path.clone() {
                    clipboard::set_text(self.hwnd, &p);
                }
            }
            menu::ID_FILE_COPY_NAME => {
                let t = self.doc().title.clone();
                clipboard::set_text(self.hwnd, &t);
            }
            menu::ID_FILE_OPEN_FOLDER => {
                if let Some(p) = self.doc().path.clone() {
                    let _ = std::process::Command::new("explorer.exe")
                        .arg(format!("/select,{}", p))
                        .spawn();
                }
            }
            menu::ID_FILE_RELOAD => {
                if let Some(p) = self.doc().path.clone() {
                    if let Ok(bytes) = std::fs::read(&p) {
                        let det = text::detect(&bytes);
                        let eol = text::detect_eol(&det.text);
                        let name = self.doc().title.clone();
                        let d = Document::from_text(&name, Some(p), &det.text, det.encoding, eol, &self.bundle);
                        self.tabs[self.active] = d;
                        self.update_title();
                        self.redraw();
                    }
                }
            }
            menu::ID_FILE_CLOSE => {
                self.close_tab(self.active);
            }
            menu::ID_FILE_CLOSE_OTHERS => {
                let keep = self.active;
                for i in (0..self.tabs.len()).rev() {
                    if i != keep {
                        if !self.close_tab(i) {
                            return;
                        }
                    }
                }
            }
            menu::ID_FILE_CLOSE_LEFT => {
                for i in (0..self.active).rev() {
                    if !self.close_tab(i) {
                        return;
                    }
                }
            }
            menu::ID_FILE_CLOSE_RIGHT => {
                while self.tabs.len() > self.active + 1 {
                    if !self.close_tab(self.active + 1) {
                        return;
                    }
                }
            }
            menu::ID_FILE_CLOSE_ALL => {
                while self.tabs.len() > 1 {
                    if !self.close_tab(self.tabs.len() - 1) {
                        return;
                    }
                }
                self.close_tab(0);
            }
            menu::ID_FILE_EXIT => unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
                    self.hwnd,
                    WM_CLOSE,
                    WPARAM(0),
                    LPARAM(0),
                );
            },
            menu::ID_EDIT_UNDO => {
                if self.doc_mut().undo() {
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_REDO => {
                if self.doc_mut().redo() {
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_CUT => {
                let sel = self.doc().selected_text();
                if !sel.is_empty() {
                    clipboard::set_text(self.hwnd, &sel);
                    self.doc_mut().delete_forward(now);
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_COPY => {
                let sel = self.doc().selected_text();
                if !sel.is_empty() {
                    clipboard::set_text(self.hwnd, &sel);
                }
            }
            menu::ID_EDIT_PASTE => {
                if let Some(txt) = clipboard::get_text(self.hwnd) {
                    self.doc_mut().insert_str(&txt, now, true);
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_CUT_APPEND => {
                let sel = self.doc().selected_text();
                if !sel.is_empty() {
                    let prev = clipboard::get_text(self.hwnd).unwrap_or_default();
                    clipboard::set_text(self.hwnd, &format!("{}{}", prev, sel));
                    self.doc_mut().delete_forward(now);
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_COPY_APPEND => {
                let sel = self.doc().selected_text();
                if !sel.is_empty() {
                    let prev = clipboard::get_text(self.hwnd).unwrap_or_default();
                    clipboard::set_text(self.hwnd, &format!("{}{}", prev, sel));
                }
            }
            menu::ID_EDIT_DUP_LINE => {
                self.doc_mut().duplicate_line(now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DELETE_LINE => {
                self.doc_mut().delete_line(now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_MOVE_UP => {
                self.doc_mut().move_line(false, now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_MOVE_DOWN => {
                self.doc_mut().move_line(true, now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_JOIN_LINES => {
                self.doc_mut().join_lines(now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_INDENT => {
                self.doc_mut().indent_lines(true, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_UNINDENT => {
                self.doc_mut().indent_lines(false, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_LINE_COMMENT => {
                self.doc_mut().toggle_line_comment(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_BLOCK_COMMENT => {
                self.doc_mut().toggle_block_comment(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_UPPER => {
                self.doc_mut().transform_case(true, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_LOWER => {
                self.doc_mut().transform_case(false, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_CAPITALIZE => {
                self.doc_mut().transform_selection(tools::capitalize_words, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_INVERT_CASE => {
                self.doc_mut().transform_selection(tools::invert_case, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_HALFWIDTH => {
                self.doc_mut().transform_selection(tools::to_halfwidth, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_FULLWIDTH => {
                self.doc_mut().transform_selection(tools::to_fullwidth, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_BLANK => {
                self.doc_mut().delete_blank_lines(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_DUP_KEEP => {
                self.doc_mut().delete_duplicated_lines_keep_order(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_TRANSPOSE => {
                self.doc_mut().transpose_chars(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_ALIGN_LEFT => { self.doc_mut().align_lines(0, now); self.update_title(); self.redraw(); }
            menu::ID_EDIT_ALIGN_CENTER => { self.doc_mut().align_lines(1, now); self.update_title(); self.redraw(); }
            menu::ID_EDIT_ALIGN_RIGHT => { self.doc_mut().align_lines(2, now); self.update_title(); self.redraw(); }
            menu::ID_EDIT_PASTE_TAIL => {
                if let Some(txt) = clipboard::get_text(self.hwnd) {
                    self.doc_mut().paste_to_line_tails(&txt, now);
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_NEWLINE_AFTER => {
                self.doc_mut().insert_blank_line(true, now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_NEWLINE_BEFORE => {
                self.doc_mut().insert_blank_line(false, now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_MONITOR_CLIP => {
                self.monitor_clip = !self.monitor_clip;
                if self.monitor_clip {
                    self.last_clip = clipboard::get_text(self.hwnd).unwrap_or_default();
                }
            }
            menu::ID_EDIT_DELETE_SEL => {
                if self.doc().has_selection() && !self.doc().read_only && !self.doc().hex_mode {
                    self.doc_mut().delete_forward(now);
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_DEL_LEAD_WS => {
                self.doc_mut().trim_lines(true, false, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_TAIL_WS => {
                self.doc_mut().trim_lines(false, true, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_TO_HEAD => {
                self.doc_mut().delete_to_line_edge(false, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_TO_END => {
                self.doc_mut().delete_to_line_edge(true, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_TAB_TO_SPACE => {
                self.doc_mut().convert_tabs_spaces(true, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_SPACE_TO_TAB => {
                self.doc_mut().convert_tabs_spaces(false, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_INSERT_DATE => {
                let s = tools::local_datetime_str(true, false);
                self.doc_mut().insert_str(&s, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_INSERT_TIME => {
                let s = tools::local_datetime_str(false, true);
                self.doc_mut().insert_str(&s, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_READONLY => {
                let ro = !self.doc().read_only;
                self.doc_mut().read_only = ro;
                self.redraw();
            }
            menu::ID_EDIT_HEX_MODE => {
                if !self.doc().hex_mode {
                    let bytes = self.doc().full_text().into_bytes();
                    let name = format!("{} [HEX]", self.doc().title);
                    let hd = Document::from_binary(&name, self.doc().path.clone(), bytes);
                    self.tabs.push(hd);
                    self.active = self.tabs.len() - 1;
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_SEL_ALL => {
                self.doc_mut().select_all();
                self.redraw();
            }
            menu::ID_SEL_WORD => {
                self.doc_mut().select_current_word();
                self.redraw();
            }
            menu::ID_SEL_SPLIT_LINES => {
                self.doc_mut().split_selection_into_lines();
                self.redraw();
            }
            menu::ID_SEL_ADD_CARET_UP => {
                self.doc_mut().add_caret_vertical(false);
                self.redraw();
            }
            menu::ID_SEL_ADD_CARET_DOWN => {
                self.doc_mut().add_caret_vertical(true);
                self.redraw();
            }
            menu::ID_SEL_ADD_ALL => {
                self.doc_mut().select_all_occurrences();
                self.redraw();
            }
            menu::ID_SEL_QUICK_NEXT => {
                if !self.doc().has_selection() {
                    self.doc_mut().select_current_word();
                } else {
                    let q = self.doc().selected_text();
                    if self.doc_mut().find_next(&q, true) {
                        self.ensure_caret_visible();
                    }
                }
                self.redraw();
            }
            menu::ID_SEL_BRACE => {
                if let Some((b1, b2)) = self.doc().find_matching_brace() {
                    let target = if self.doc().caret.line == b1.line && (self.doc().caret.col == b1.col || self.doc().caret.col == b1.col + 1) {
                        b2
                    } else {
                        b1
                    };
                    self.doc_mut().move_caret(target, false);
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_SEL_TO_BRACE => {
                if let Some((b1, b2)) = self.doc().find_matching_brace() {
                    let (a, c) = if b1 <= b2 { (b1, Pos { line: b2.line, col: b2.col + 1 }) } else { (b2, Pos { line: b1.line, col: b1.col + 1 }) };
                    let d = self.doc_mut();
                    d.anchor = a;
                    d.caret = c;
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_SEL_JUMP_OUT_PAIR => {
                if self.doc_mut().jump_out_of_pair() {
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_VIEW_ZOOM_IN => self.set_zoom(self.zoom + 1),
            menu::ID_VIEW_ZOOM_OUT => self.set_zoom(self.zoom - 1),
            menu::ID_VIEW_ZOOM_RESET => self.set_zoom(0),
            menu::ID_VIEW_INDENT_GUIDES => {
                self.show_guides = !self.show_guides;
                self.redraw();
            }
            menu::ID_VIEW_WHITESPACE => {
                self.show_whitespace = !self.show_whitespace;
                self.redraw();
            }
            menu::ID_VIEW_COL_MARKER => {
                self.show_col_marker = !self.show_col_marker;
                self.redraw();
            }
            menu::ID_VIEW_HIGHLIGHT_SEL => {
                self.highlight_sel = !self.highlight_sel;
                self.redraw();
            }
            menu::ID_VIEW_WORD_WRAP => {
                self.word_wrap = !self.word_wrap;
                if self.word_wrap {
                    self.doc_mut().scroll_x = 0.0;
                }
                self.ensure_caret_visible();
                self.redraw();
            }
            menu::ID_VIEW_FOCUS_MODE => {
                self.focus_mode = !self.focus_mode;
                self.layout_find_bar();
                self.redraw();
            }
            menu::ID_VIEW_FULLSCREEN => unsafe {
                self.fullscreen = !self.fullscreen;
                let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE) as u32;
                if self.fullscreen {
                    let _ = windows::Win32::UI::WindowsAndMessaging::GetWindowRect(self.hwnd, &mut self.saved_rect);
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, (style & !WS_OVERLAPPEDWINDOW.0) as isize);
                    let _ = ShowWindow(self.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_MAXIMIZE);
                } else {
                    SetWindowLongPtrW(self.hwnd, GWL_STYLE, (style | WS_OVERLAPPEDWINDOW.0) as isize);
                    let r = self.saved_rect;
                    let _ = SetWindowPos(
                        self.hwnd,
                        HWND_TOP,
                        r.left,
                        r.top,
                        (r.right - r.left).max(720),
                        (r.bottom - r.top).max(460),
                        SWP_FRAMECHANGED,
                    );
                    let _ = ShowWindow(self.hwnd, SW_SHOW);
                }
            },
            menu::ID_VIEW_FOLD_ALL => {
                self.doc_mut().fold_all();
                self.redraw();
            }
            menu::ID_VIEW_UNFOLD_ALL => {
                self.doc_mut().unfold_all();
                self.redraw();
            }
            menu::ID_VIEW_FOLD_L2 => { self.doc_mut().fold_to_level(2); self.redraw(); }
            menu::ID_VIEW_FOLD_L3 => { self.doc_mut().fold_to_level(3); self.redraw(); }
            menu::ID_VIEW_FOLD_L4 => { self.doc_mut().fold_to_level(4); self.redraw(); }
            menu::ID_DOCK_TOGGLE => { self.dock_visible = !self.dock_visible; self.redraw(); }
            menu::ID_DOCK_FILES => { self.dock_visible = true; self.dock_tab = dock::DockTab::Files; self.dock_scroll = 0.0; self.redraw(); }
            menu::ID_DOCK_OPEN => { self.dock_visible = true; self.dock_tab = dock::DockTab::OpenTabs; self.dock_scroll = 0.0; self.redraw(); }
            menu::ID_DOCK_OUTLINE => { self.dock_visible = true; self.dock_tab = dock::DockTab::Outline; self.dock_scroll = 0.0; self.redraw(); }
            menu::ID_DOCK_BOOKMARKS => { self.dock_visible = true; self.dock_tab = dock::DockTab::Bookmarks; self.dock_scroll = 0.0; self.redraw(); }
            menu::ID_DOCK_SNIPPETS => { self.dock_visible = true; self.dock_tab = dock::DockTab::Snippets; self.dock_scroll = 0.0; self.redraw(); }
            menu::ID_PANEL_CLOSE => { self.panel_visible = false; self.redraw(); }
            menu::ID_FILE_RELOAD_UTF8 => self.reload_active_with_encoding("utf-8"),
            menu::ID_FILE_RELOAD_GBK => self.reload_active_with_encoding("gbk"),
            menu::ID_FILE_RELOAD_UTF16LE => self.reload_active_with_encoding("utf-16le"),
            menu::ID_FILE_RELOAD_UTF16BE => self.reload_active_with_encoding("utf-16be"),
            menu::ID_VIEW_TOGGLE_DARK => self.toggle_dark_theme(),
            menu::ID_VIEW_GRAYSCALE_AA => {
                self.app_state.grayscale_aa = !self.app_state.grayscale_aa;
                self.app_state.save();
                self.redraw();
            }
            menu::ID_DOCK_GIT => {
                self.dock_visible = true;
                self.dock_tab = dock::DockTab::Git;
                self.dock_scroll = 0.0;
                self.refresh_git();
                self.redraw();
            }
            menu::ID_FIND_OPEN => self.show_find_bar(false),
            menu::ID_FIND_REPLACE => self.show_find_bar(true),
            menu::ID_FIND_ALL => {
                let q = Self::widget_text(self.find.find_edit);
                let cs = self.find_case();
                if q.is_empty() {
                    let sel = self.doc().selected_text();
                    if !sel.is_empty() {
                        self.execute_find_all_current(&sel, cs);
                    } else {
                        self.show_find_bar(false);
                    }
                } else {
                    self.execute_find_all_current(&q, cs);
                }
            }
            menu::ID_FIND_IN_FILES => self.show_find_in_files_bar(),
            menu::ID_FIND_GOTO_ANYTHING => self.show_goto_anything_bar(),
            menu::ID_FIND_GOTO_LINE => self.show_goto_bar(),
            menu::ID_FIND_NEXT => {
                let q = Self::widget_text(self.find.find_edit);
                if self.find.git_commit_mode {
                    self.execute_git_commit_from_bar(&q);
                    return;
                }
                let cs = self.find_case();
                let rx = self.find_regex();
                if q.is_empty() {
                    self.show_find_bar(false);
                } else if self.doc_mut().find_next_opt(&q, cs, rx) {
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_FIND_PREV => {
                let q = Self::widget_text(self.find.find_edit);
                let cs = self.find_case();
                let rx = self.find_regex();
                if q.is_empty() {
                    self.show_find_bar(false);
                } else if self.doc_mut().find_prev_opt(&q, cs, rx) {
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_MARKER_TOGGLE => { self.doc_mut().toggle_bookmark(); self.redraw(); }
            menu::ID_MARKER_NEXT => {
                if self.doc_mut().next_bookmark(true) {
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_MARKER_PREV => {
                if self.doc_mut().next_bookmark(false) {
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_MARKER_CLEAR => { self.doc_mut().clear_bookmarks(); self.redraw(); }
            menu::ID_EOL_CRLF => { self.doc_mut().eol = "CRLF".into(); self.doc_mut().dirty = true; self.redraw(); }
            menu::ID_EOL_LF => { self.doc_mut().eol = "LF".into(); self.doc_mut().dirty = true; self.redraw(); }
            menu::ID_TOOL_SORT_ASC => { self.doc_mut().sort_lines(true, false, now); self.update_title(); self.redraw(); }
            menu::ID_TOOL_SORT_DESC => { self.doc_mut().sort_lines(false, false, now); self.update_title(); self.redraw(); }
            menu::ID_TOOL_SORT_DEDUP => { self.doc_mut().sort_lines(true, true, now); self.update_title(); self.redraw(); }
            menu::ID_TOOL_SEQ_NUM => { self.doc_mut().add_line_numbers(now); self.update_title(); self.redraw(); }
            menu::ID_TOOL_SUM_SEL => {
                let txt = if self.doc().has_selection() { self.doc().selected_text() } else { self.doc().lines[self.doc().caret.line].clone() };
                let (sum, cnt) = tools::sum_numbers_in_text(&txt);
                rfd::MessageDialog::new()
                    .set_title("选区数字求和")
                    .set_description(&format!("共匹配 {} 个数字，合计：{}", cnt, sum))
                    .show();
            }
            menu::ID_TOOL_B64_ENC => {
                self.doc_mut().transform_selection(|s| tools::base64_encode(s.as_bytes()), now);
                self.update_title();
                self.redraw();
            }
            menu::ID_TOOL_B64_DEC => {
                let sel = self.doc().selected_text();
                if let Ok(bytes) = tools::base64_decode(&sel) {
                    let dec = String::from_utf8_lossy(&bytes).into_owned();
                    let (s, _) = self.doc().selection_range();
                    self.doc_mut().insert_str(&dec, now, true);
                    self.doc_mut().anchor = s;
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_TOOL_ENCRYPT => {
                self.doc_mut().transform_selection(tools::encrypt_text, now);
                self.update_title();
                self.redraw();
            }
            menu::ID_TOOL_DECRYPT => {
                let sel = self.doc().selected_text();
                if let Ok(dec) = tools::decrypt_text(&sel) {
                    let (s, _) = self.doc().selection_range();
                    self.doc_mut().insert_str(&dec, now, true);
                    self.doc_mut().anchor = s;
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_TOOL_STATS => {
                let st = self.doc().stats();
                rfd::MessageDialog::new()
                    .set_title("文档统计")
                    .set_description(&format!(
                        "总行数：{}\n总字符数（含空白）：{}\n非空白字符数：{}\n词数：{}\nUTF-8 字节数：{}",
                        st.lines, st.chars_with_spaces, st.chars_no_spaces, st.words, st.utf8_bytes
                    ))
                    .show();
            }
            menu::ID_JSON_FORMAT => self.apply_json_transform(tools::json_format),
            menu::ID_JSON_MINIFY => self.apply_json_transform(tools::json_minify),
            menu::ID_JSON_SORT => self.apply_json_transform(tools::json_sort_and_format),
            menu::ID_JSON_VALIDATE => {
                let input = if self.doc().has_selection() {
                    self.doc().selected_text()
                } else {
                    self.doc().full_text()
                };
                let (title, msg, level) = match tools::json_validate(&input) {
                    Ok(ok) => ("JSON 校验通过", ok, rfd::MessageLevel::Info),
                    Err(err) => ("JSON 校验失败", err, rfd::MessageLevel::Warning),
                };
                rfd::MessageDialog::new()
                    .set_title(title)
                    .set_description(&msg)
                    .set_level(level)
                    .show();
            }
            menu::ID_JSON_ESCAPE => self.apply_json_transform(|s| Ok(tools::json_escape(s))),
            menu::ID_JSON_UNESCAPE => self.apply_json_transform(tools::json_unescape),
            menu::ID_MD_FORMAT_TABLE => {
                let lines = self.doc().lines.clone();
                let (new_lines, cnt) = tools::markdown_format_tables(&lines);
                if cnt == 0 {
                    rfd::MessageDialog::new()
                        .set_title("格式化 GFM 表格")
                        .set_description("当前文档未检测到可格式化的 Markdown 表格。")
                        .show();
                } else {
                    let cur = self.doc().caret;
                    let text = new_lines.join("\n");
                    self.doc_mut().select_all();
                    self.doc_mut().insert_str(&text, now, true);
                    let safe_l = cur.line.min(self.doc().lines.len().saturating_sub(1));
                    self.doc_mut().move_caret(Pos { line: safe_l, col: 0 }, false);
                    self.ensure_caret_visible();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_MD_INSERT_TABLE => {
                let skel = tools::markdown_insert_table(3, 3);
                self.doc_mut().insert_str(&skel, now, true);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_TOGGLE_TASK => {
                let (s, e) = self.doc().selection_range();
                let lines = self.doc().lines.clone();
                let new_lines = tools::markdown_toggle_task_lines(&lines, s.line, e.line);
                let text = new_lines.join("\n");
                self.doc_mut().select_all();
                self.doc_mut().insert_str(&text, now, true);
                self.doc_mut().move_caret(s, false);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_HEADING_1 | menu::ID_MD_HEADING_2 | menu::ID_MD_HEADING_3 => {
                let lv = match id {
                    menu::ID_MD_HEADING_1 => 1,
                    menu::ID_MD_HEADING_2 => 2,
                    _ => 3,
                };
                let l = self.doc().caret.line;
                let updated = tools::markdown_set_heading(&self.doc().lines[l], lv);
                let end_col = self.doc().lines[l].chars().count();
                let d = self.doc_mut();
                d.anchor = Pos { line: l, col: 0 };
                d.caret = Pos { line: l, col: end_col };
                d.insert_str(&updated, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_GIT_REFRESH => {
                self.refresh_git();
                self.redraw();
            }
            menu::ID_GIT_COMMIT => self.show_git_commit_bar(),
            menu::ID_GIT_PULL => {
                if let Some(root) = self.git_state.root.clone().or_else(|| git::find_repo_root(&self.git_base_dir())) {
                    match git::pull_ff(&root) {
                        Ok(out) => {
                            self.refresh_git();
                            self.redraw();
                            rfd::MessageDialog::new().set_title("Git 拉取").set_description(out.trim()).show();
                        }
                        Err(e) => {
                            rfd::MessageDialog::new().set_title("Git 拉取失败").set_description(&e).set_level(rfd::MessageLevel::Warning).show();
                        }
                    }
                }
            }
            menu::ID_GIT_PUSH => {
                if let Some(root) = self.git_state.root.clone().or_else(|| git::find_repo_root(&self.git_base_dir())) {
                    match git::push(&root) {
                        Ok(out) => {
                            self.refresh_git();
                            self.redraw();
                            let msg = if out.trim().is_empty() { "推送成功。" } else { out.trim() };
                            rfd::MessageDialog::new().set_title("Git 推送").set_description(msg).show();
                        }
                        Err(e) => {
                            rfd::MessageDialog::new().set_title("Git 推送失败").set_description(&e).set_level(rfd::MessageLevel::Warning).show();
                        }
                    }
                }
            }
            menu::ID_GIT_LOG => {
                self.refresh_git();
                let body = if self.git_state.recent_commits.is_empty() {
                    "暂无提交记录。".to_string()
                } else {
                    self.git_state.recent_commits.join("\n")
                };
                rfd::MessageDialog::new().set_title("Git 最近提交日志").set_description(&body).show();
            }
            menu::ID_GIT_OPEN => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    let full = root.join(&f.path);
                    if let Some(s) = full.to_str() {
                        self.open_path(s);
                    }
                }
            }
            menu::ID_GIT_DIFF => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    match git::file_diff(&root, &f.path, f.staged) {
                        Ok(diff_txt) => {
                            let content = if diff_txt.trim().is_empty() {
                                "(无差异)".to_string()
                            } else {
                                diff_txt
                            };
                            let mut d = Document::from_text(&format!("Git Diff: {}", f.path), None, &content, "utf-8", "LF", &self.bundle);
                            d.read_only = true;
                            self.tabs.push(d);
                            self.active = self.tabs.len() - 1;
                            self.update_title();
                            self.redraw();
                        }
                        Err(e) => {
                            rfd::MessageDialog::new().set_title("Git Diff 失败").set_description(&e).show();
                        }
                    }
                }
            }
            menu::ID_GIT_STAGE => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    if let Err(e) = git::stage_file(&root, &f.path) {
                        rfd::MessageDialog::new().set_title("暂存失败").set_description(&e).show();
                    }
                    self.refresh_git();
                    self.redraw();
                }
            }
            menu::ID_GIT_UNSTAGE => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    if let Err(e) = git::unstage_file(&root, &f.path) {
                        rfd::MessageDialog::new().set_title("取消暂存失败").set_description(&e).show();
                    }
                    self.refresh_git();
                    self.redraw();
                }
            }
            menu::ID_GIT_DISCARD => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    let ans = rfd::MessageDialog::new()
                        .set_title("丢弃更改")
                        .set_description(&format!("确定丢弃 “{}” 的未暂存更改吗？此操作无法撤销。", f.path))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show();
                    if ans == rfd::MessageDialogResult::Yes {
                        if let Err(e) = git::discard_file(&root, &f.path) {
                            rfd::MessageDialog::new().set_title("丢弃失败").set_description(&e).show();
                        }
                        self.refresh_git();
                        self.redraw();
                    }
                }
            }
            menu::ID_GIT_IGNORE => {
                if let (Some(root), Some(f)) = (self.git_state.root.clone(), self.git_selected_file.clone()) {
                    if let Err(e) = git::add_to_gitignore(&root, &f.path) {
                        rfd::MessageDialog::new().set_title("写入 .gitignore 失败").set_description(&e).show();
                    }
                    self.refresh_git();
                    self.redraw();
                }
            }
            menu::ID_CONFLICT_NEXT => {
                let blocks = git::scan_conflicts(&self.doc().lines);
                if blocks.is_empty() {
                    rfd::MessageDialog::new().set_title("合并冲突").set_description("文件中没有检测到冲突标记。").show();
                } else {
                    let cur = self.doc().caret.line;
                    let target = blocks
                        .iter()
                        .find(|b| b.start > cur)
                        .unwrap_or(&blocks[0]);
                    self.doc_mut().move_caret(Pos { line: target.start, col: 0 }, false);
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
            menu::ID_CONFLICT_CURRENT => self.resolve_conflict_action(git::ConflictChoice::Current, false),
            menu::ID_CONFLICT_INCOMING => self.resolve_conflict_action(git::ConflictChoice::Incoming, false),
            menu::ID_CONFLICT_BOTH => self.resolve_conflict_action(git::ConflictChoice::Both, false),
            menu::ID_CONFLICT_NEITHER => self.resolve_conflict_action(git::ConflictChoice::Neither, false),
            menu::ID_CONFLICT_ALL_CURRENT => self.resolve_conflict_action(git::ConflictChoice::Current, true),
            menu::ID_CONFLICT_ALL_INCOMING => self.resolve_conflict_action(git::ConflictChoice::Incoming, true),
            menu::ID_TOOL_DIFF => {
                self.open_diff_dialog(diff::DiffOptions {
                    inline_diff: true,
                    ..Default::default()
                });
            }
            menu::ID_TOOL_DIFF_IGNORE_WS => {
                self.open_diff_dialog(diff::DiffOptions {
                    ignore_case: true,
                    ignore_all_ws: true,
                    ignore_blank_lines: true,
                    inline_diff: true,
                    ..Default::default()
                });
            }
            menu::ID_WIN_CLONE => {
                let cur = self.doc();
                let mut d = Document::from_text(&format!("{} (副本)", cur.title), None, &cur.full_text(), &cur.encoding, &cur.eol, &self.bundle);
                d.apply_syntax(&cur.syntax_name, &self.bundle);
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                self.update_title();
                self.redraw();
            }
            menu::ID_WIN_TOPMOST => unsafe {
                self.topmost = !self.topmost;
                let after = if self.topmost {
                    windows::Win32::UI::WindowsAndMessaging::HWND_TOPMOST
                } else {
                    windows::Win32::UI::WindowsAndMessaging::HWND_NOTOPMOST
                };
                let _ = SetWindowPos(
                    self.hwnd,
                    after,
                    0, 0, 0, 0,
                    windows::Win32::UI::WindowsAndMessaging::SWP_NOMOVE
                        | windows::Win32::UI::WindowsAndMessaging::SWP_NOSIZE,
                );
            }
            menu::ID_WIN_TRANS_100 => unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as isize);
                let _ = SetLayeredWindowAttributes(self.hwnd, windows::Win32::Foundation::COLORREF(0), 255, LWA_ALPHA);
            }
            menu::ID_WIN_TRANS_85 => unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as isize);
                let _ = SetLayeredWindowAttributes(self.hwnd, windows::Win32::Foundation::COLORREF(0), 217, LWA_ALPHA);
            }
            menu::ID_WIN_TRANS_70 => unsafe {
                let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE) as u32;
                SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, (ex | WS_EX_LAYERED.0) as isize);
                let _ = SetLayeredWindowAttributes(self.hwnd, windows::Win32::Foundation::COLORREF(0), 178, LWA_ALPHA);
            }
            menu::ID_ENC_UTF8 => {
                self.doc_mut().encoding = "utf-8".into();
                self.doc_mut().dirty = true;
                self.redraw();
            }
            menu::ID_ENC_UTF8_BOM => {
                self.doc_mut().encoding = "utf-8-bom".into();
                self.doc_mut().dirty = true;
                self.redraw();
            }
            menu::ID_ENC_GBK => {
                self.doc_mut().encoding = "gbk".into();
                self.doc_mut().dirty = true;
                self.redraw();
            }
            menu::ID_ENC_UTF16LE => {
                self.doc_mut().encoding = "utf-16le".into();
                self.doc_mut().dirty = true;
                self.redraw();
            }
            menu::ID_ENC_UTF16BE => {
                self.doc_mut().encoding = "utf-16be".into();
                self.doc_mut().dirty = true;
                self.redraw();
            }
            menu::ID_WIN_NEXT_TAB => {
                if self.tabs.len() > 1 {
                    self.active = (self.active + 1) % self.tabs.len();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_WIN_PREV_TAB => {
                if self.tabs.len() > 1 {
                    self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_HELP_ABOUT => {
                rfd::MessageDialog::new()
                    .set_title("关于 MiniEdit")
                    .set_description(
                        "MiniEdit 2.1.11（原生 Win32 + DirectWrite 版）\n\n\
                         轻量级独立桌面代码编辑器，直接解释 syntax/*.mac 与 theme/*.ini 规则文件。",
                    )
                    .show();
            }
            x if (menu::ID_THEME_BASE..menu::ID_SYNTAX_BASE).contains(&x) => {
                let idx = x - menu::ID_THEME_BASE;
                if let Some(name) = self.bundle.theme_names.get(idx).cloned() {
                    self.theme = self.bundle.load_theme(&name);
                    self.app_state.theme = name;
                    self.app_state.save();
                    self.redraw();
                }
            }
            x if x >= menu::ID_SYNTAX_BASE => {
                let idx = x - menu::ID_SYNTAX_BASE;
                if let Some(name) = self.bundle.syntax_names.get(idx).cloned() {
                    let b = &self.bundle;
                    self.tabs[self.active].apply_syntax(&name, b);
                    self.redraw();
                }
            }
            _ => {}
        }
    }

    fn handle_key(&mut self, vk: u32) -> bool {
        let ctrl = key_down(VK_CONTROL.0);
        let shift = key_down(VK_SHIFT.0);
        let alt = key_down(VK_MENU.0);

        if ctrl && alt {
            match vk {
                0x26 => { self.handle_command(menu::ID_SEL_ADD_CARET_UP); return true; }
                0x28 => { self.handle_command(menu::ID_SEL_ADD_CARET_DOWN); return true; }
                0x44 => { self.handle_command(menu::ID_VIEW_TOGGLE_DARK); return true; } // Ctrl+Alt+D
                _ => {}
            }
        }

        if ctrl && !alt {
            if vk <= 0xFF {
                match vk as u8 {
                    b'G' if shift => { self.handle_command(menu::ID_DOCK_GIT); return true; }
                    b'L' if shift => { self.handle_command(menu::ID_SEL_SPLIT_LINES); return true; }
                    b'N' => { self.handle_command(menu::ID_FILE_NEW); return true; }
                    b'O' => { self.handle_command(menu::ID_FILE_OPEN); return true; }
                    b'S' if shift => { self.handle_command(menu::ID_FILE_SAVE_AS); return true; }
                    b'S' => { self.handle_command(menu::ID_FILE_SAVE); return true; }
                    b'W' => { self.handle_command(menu::ID_FILE_CLOSE); return true; }
                    b'Z' => { self.handle_command(menu::ID_EDIT_UNDO); return true; }
                    b'Y' => { self.handle_command(menu::ID_EDIT_REDO); return true; }
                    b'X' => { self.handle_command(menu::ID_EDIT_CUT); return true; }
                    b'C' => { self.handle_command(menu::ID_EDIT_COPY); return true; }
                    b'V' => { self.handle_command(menu::ID_EDIT_PASTE); return true; }
                    b'A' => { self.handle_command(menu::ID_SEL_ALL); return true; }
                    b'J' => { self.handle_command(menu::ID_EDIT_DUP_LINE); return true; }
                    b'L' => { self.handle_command(menu::ID_EDIT_DELETE_LINE); return true; }
                    b'U' if shift => { self.handle_command(menu::ID_EDIT_LOWER); return true; }
                    b'U' => { self.handle_command(menu::ID_EDIT_UPPER); return true; }
                    b'F' if shift => { self.handle_command(menu::ID_FIND_IN_FILES); return true; }
                    b'F' => { self.handle_command(menu::ID_FIND_OPEN); return true; }
                    b'P' => { self.handle_command(menu::ID_FIND_GOTO_ANYTHING); return true; }
                    b'B' => { self.handle_command(menu::ID_DOCK_TOGGLE); return true; }
                    b'H' => { self.handle_command(menu::ID_FIND_REPLACE); return true; }
                    b'G' => { self.handle_command(menu::ID_FIND_GOTO_LINE); return true; }
                    b'D' if shift => { self.handle_command(menu::ID_SEL_ADD_ALL); return true; }
                    b'D' => { self.handle_command(menu::ID_SEL_QUICK_NEXT); return true; }
                    b'I' if shift => { self.handle_command(menu::ID_EDIT_UNINDENT); return true; }
                    b'I' => { self.handle_command(menu::ID_EDIT_INDENT); return true; }
                    b'T' if shift => { self.handle_command(menu::ID_FILE_REOPEN_CLOSED); return true; }
                    b'T' => { self.handle_command(menu::ID_EDIT_TRANSPOSE); return true; }
                    0x08 => { self.doc_mut().delete_word(false, now_ms()); self.ensure_caret_visible(); self.update_title(); self.redraw(); return true; }
                    0x2E => { self.doc_mut().delete_word(true, now_ms()); self.ensure_caret_visible(); self.update_title(); self.redraw(); return true; }
                    0x0D if shift => { self.handle_command(menu::ID_EDIT_NEWLINE_BEFORE); return true; }
                    0x0D => { self.handle_command(menu::ID_EDIT_NEWLINE_AFTER); return true; }
                    b'K' => { self.handle_command(menu::ID_VIEW_FOCUS_MODE); return true; }
                    0xBF if shift => { self.handle_command(menu::ID_EDIT_BLOCK_COMMENT); return true; }
                    0xBF => { self.handle_command(menu::ID_EDIT_LINE_COMMENT); return true; }
                    0xDD if shift => { self.handle_command(menu::ID_SEL_TO_BRACE); return true; }
                    0xDD => { self.handle_command(menu::ID_SEL_BRACE); return true; }
                    0xC0 => { self.handle_command(menu::ID_SEL_JUMP_OUT_PAIR); return true; }
                    0x71 => { self.handle_command(menu::ID_MARKER_TOGGLE); return true; } // Ctrl+F2
                    0x25 => { self.doc_mut().move_word(false, shift); self.ensure_caret_visible(); self.redraw(); return true; }
                    0x27 => { self.doc_mut().move_word(true, shift); self.ensure_caret_visible(); self.redraw(); return true; }
                    0xBB => { self.handle_command(menu::ID_VIEW_ZOOM_IN); return true; }
                    0xBD => { self.handle_command(menu::ID_VIEW_ZOOM_OUT); return true; }
                    b'0' => { self.handle_command(menu::ID_VIEW_ZOOM_RESET); return true; }
                    0x09 => {
                        self.handle_command(if shift { menu::ID_WIN_PREV_TAB } else { menu::ID_WIN_NEXT_TAB });
                        return true;
                    }
                    0x24 => {
                        self.doc_mut().move_caret(Pos { line: 0, col: 0 }, shift);
                        self.ensure_caret_visible();
                        self.redraw();
                        return true;
                    }
                    0x23 => {
                        let last = self.doc().lines.len().saturating_sub(1);
                        let col = self.doc().lines[last].chars().count();
                        self.doc_mut().move_caret(Pos { line: last, col }, shift);
                        self.ensure_caret_visible();
                        self.redraw();
                        return true;
                    }
                    _ => {}
                }
            }
        }

        if alt && !ctrl {
            match vk {
                0x26 => { self.handle_command(menu::ID_EDIT_MOVE_UP); return true; }
                0x28 => { self.handle_command(menu::ID_EDIT_MOVE_DOWN); return true; }
                0x57 => { self.handle_command(menu::ID_SEL_WORD); return true; } // Alt+W
                0x5A => { self.handle_command(menu::ID_VIEW_WORD_WRAP); return true; } // Alt+Z
                _ => {}
            }
        }

        let now = now_ms();
        match vk {
            0x71 => { self.handle_command(if shift { menu::ID_MARKER_PREV } else { menu::ID_MARKER_NEXT }); return true; } // F2
            0x72 => { self.handle_command(if shift { menu::ID_FIND_PREV } else { menu::ID_FIND_NEXT }); return true; } // F3
            0x74 => { self.handle_command(menu::ID_FILE_RELOAD); return true; } // F5
            0x78 => { self.handle_command(if shift { menu::ID_TOOL_SORT_DESC } else { menu::ID_TOOL_SORT_ASC }); return true; } // F9
            0x7A => { self.handle_command(menu::ID_VIEW_FULLSCREEN); return true; } // F11
            0x1B => { // Esc
                if self.find.visible {
                    self.hide_find_bar();
                    return true;
                }
                if !self.doc().extra_carets.is_empty() {
                    self.doc_mut().clear_extra_carets();
                    self.redraw();
                    return true;
                }
            }
            0x25 => { self.doc_mut().move_left(shift); self.ensure_caret_visible(); self.redraw(); return true; }
            0x27 => { self.doc_mut().move_right(shift); self.ensure_caret_visible(); self.redraw(); return true; }
            0x26 => { self.doc_mut().move_up(shift); self.ensure_caret_visible(); self.redraw(); return true; }
            0x28 => { self.doc_mut().move_down(shift); self.ensure_caret_visible(); self.redraw(); return true; }
            0x24 => {
                let l = self.doc().caret.line;
                self.doc_mut().move_caret(Pos { line: l, col: 0 }, shift);
                self.ensure_caret_visible();
                self.redraw();
                return true;
            }
            0x23 => {
                let l = self.doc().caret.line;
                let col = self.doc().lines[l].chars().count();
                self.doc_mut().move_caret(Pos { line: l, col }, shift);
                self.ensure_caret_visible();
                self.redraw();
                return true;
            }
            0x21 => { // PgUp
                let step = (self.editor_height() / self.line_h).max(1.0) as usize;
                let nl = self.doc().caret.line.saturating_sub(step);
                let col = self.doc().caret.col;
                self.doc_mut().move_caret(Pos { line: nl, col }, shift);
                self.ensure_caret_visible();
                self.redraw();
                return true;
            }
            0x22 => { // PgDn
                let step = (self.editor_height() / self.line_h).max(1.0) as usize;
                let nl = (self.doc().caret.line + step).min(self.doc().lines.len().saturating_sub(1));
                let col = self.doc().caret.col;
                self.doc_mut().move_caret(Pos { line: nl, col }, shift);
                self.ensure_caret_visible();
                self.redraw();
                return true;
            }
            0x2E => { // Delete
                self.doc_mut().delete_forward(now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
                return true;
            }
            0x08 => { // Backspace
                self.doc_mut().backspace(now);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
                return true;
            }
            0x0D => { // Enter
                let cur_line = self.doc().lines[self.doc().caret.line].clone();
                let indent: String = cur_line
                    .chars()
                    .take_while(|c| *c == ' ' || *c == '\t')
                    .collect();
                self.doc_mut().insert_str(&format!("\n{}", indent), now, false);
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
                return true;
            }
            0x09 => { // Tab：命中代码片段简写则展开，否则插入 4 空格
                let mut expanded = None;
                if !self.doc().has_selection() {
                    if let Some((ws, we, word)) = self.doc().word_at(self.doc().caret) {
                        if we == self.doc().caret {
                            let key = snippets::snippet_key_for_syntax(&self.doc().syntax_name);
                            if let Some(list) = self.snippets.get(key) {
                                if let Some(sn) = list.iter().find(|s| s.trigger == word) {
                                    expanded = Some((ws, we, snippets::expand_snippet_body(&sn.body, "")));
                                }
                            }
                        }
                    }
                }
                if let Some((ws, we, body)) = expanded {
                    let d = self.doc_mut();
                    d.anchor = ws;
                    d.caret = we;
                    d.insert_str(&body, now, true);
                } else {
                    self.doc_mut().insert_str("    ", now, false);
                }
                self.ensure_caret_visible();
                self.update_title();
                self.redraw();
                return true;
            }
            _ => {}
        }
        false
    }
}

thread_local! {
    static PENDING_CHAR_SURROGATE: RefCell<Option<u16>> = const { RefCell::new(None) };
}

unsafe fn get_app(hwnd: HWND) -> Option<&'static mut EditorApp> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EditorApp;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_CREATE {
        if let Ok(app) = EditorApp::new(hwnd) {
            let boxed = Box::new(app);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(boxed) as isize);
            let _ = DragAcceptFiles(hwnd, true);
            SetTimer(hwnd, TIMER_CARET, 530, None);
        }
        return LRESULT(0);
    }

    let Some(app) = get_app(hwnd) else {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    };

    match msg {
        WM_SETCURSOR => {
            if (lparam.0 & 0xffff) as u32 == HTCLIENT {
                let mut pt = POINT::default();
                if GetCursorPos(&mut pt).is_ok() && ScreenToClient(hwnd, &mut pt).as_bool() {
                    let scale = (app.dpi / 96.0).max(1.0);
                    let x = pt.x as f32 / scale;
                    let y = pt.y as f32 / scale;
                    let ed_top = app.editor_top();
                    let sb_h = if app.focus_mode { 0.0 } else { STATUS_BAR_H };
                    let ed_bottom = (app.client_dip().3 - sb_h - app.panel_height()).max(ed_top);
                    if x >= app.dock_width() + GUTTER_W && x < app.client_dip().2 - SCROLLBAR_W && y >= ed_top && y < ed_bottom {
                        let _ = SetCursor(LoadCursorW(None, IDC_IBEAM).unwrap_or_default());
                        return LRESULT(1);
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SIZE => {
            if let Some(ref rt) = app.rt {
                let w = (lparam.0 & 0xffff) as u32;
                let h = ((lparam.0 >> 16) & 0xffff) as u32;
                let _ = rt.Resize(&D2D_SIZE_U {
                    width: w.max(1),
                    height: h.max(1),
                });
            }
            app.layout_find_bar();
            app.redraw();
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            app.paint();
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_CARET {
                app.caret_visible = !app.caret_visible;
                if app.monitor_clip {
                    if let Some(cur) = clipboard::get_text(hwnd) {
                        if !cur.is_empty() && cur != app.last_clip {
                            app.last_clip = cur.clone();
                            let last = app.doc().lines.len().saturating_sub(1);
                            let col = app.doc().lines[last].chars().count();
                            app.doc_mut().move_caret(Pos { line: last, col }, false);
                            app.doc_mut().insert_str(&format!("\n{}", cur), now_ms(), true);
                            app.update_title();
                        }
                    }
                }
                app.redraw();
            }
            LRESULT(0)
        }
        WM_SETFOCUS => {
            app.caret_visible = true;
            app.redraw();
            LRESULT(0)
        }
        WM_KILLFOCUS => {
            app.caret_visible = false;
            app.redraw();
            LRESULT(0)
        }
        WM_IME_STARTCOMPOSITION => {
            app.update_ime_pos();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xffff) as usize;
            match id as i32 {
                ID_CTRL_FIND_PREV => {
                    let q = EditorApp::widget_text(app.find.find_edit);
                    let cs = app.find_case();
                    let rx = app.find_regex();
                    if app.doc_mut().find_prev_opt(&q, cs, rx) {
                        app.ensure_caret_visible();
                        app.redraw();
                    }
                }
                ID_CTRL_FIND_NEXT => {
                    let q = EditorApp::widget_text(app.find.find_edit);
                    if app.find.goto_mode {
                        if let Ok(line_num) = q.trim().parse::<usize>() {
                            let target = line_num.saturating_sub(1);
                            app.doc_mut().move_caret(Pos { line: target, col: 0 }, false);
                            app.ensure_caret_visible();
                            app.hide_find_bar();
                        }
                    } else if app.find.find_in_files_mode {
                        let cs = app.find_case();
                        app.execute_find_in_files(&q, cs);
                        app.hide_find_bar();
                    } else if app.find.goto_anything_mode {
                        app.execute_goto_anything(&q);
                    } else if app.find.git_commit_mode {
                        app.execute_git_commit_from_bar(&q);
                    } else {
                        let cs = app.find_case();
                        let rx = app.find_regex();
                        if app.doc_mut().find_next_opt(&q, cs, rx) {
                            app.ensure_caret_visible();
                            app.redraw();
                        }
                    }
                }
                ID_CTRL_REPL_ONE => {
                    let q = EditorApp::widget_text(app.find.find_edit);
                    let r = EditorApp::widget_text(app.find.repl_edit);
                    let cs = app.find_case();
                    let rx = app.find_regex();
                    if app.doc_mut().replace_current_opt(&q, &r, cs, rx, now_ms()) {
                        app.ensure_caret_visible();
                        app.update_title();
                        app.redraw();
                    }
                }
                ID_CTRL_REPL_ALL => {
                    let q = EditorApp::widget_text(app.find.find_edit);
                    let r = EditorApp::widget_text(app.find.repl_edit);
                    let cs = app.find_case();
                    let rx = app.find_regex();
                    app.doc_mut().replace_all_opt(&q, &r, cs, rx, now_ms());
                    app.update_title();
                    app.redraw();
                }
                ID_CTRL_FIND_CLOSE => app.hide_find_bar(),
                _ => app.handle_command(id),
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            app.caret_visible = true;
            if app.handle_key(wparam.0 as u32) {
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CHAR => {
            let code = wparam.0 as u16;
            if code < 0x20 || code == 0x7f {
                return LRESULT(0);
            }
            if (0xD800..=0xDBFF).contains(&code) {
                PENDING_CHAR_SURROGATE.with(|c| *c.borrow_mut() = Some(code));
                return LRESULT(0);
            }
            let s = if (0xDC00..=0xDFFF).contains(&code) {
                let hi = PENDING_CHAR_SURROGATE.with(|c| c.borrow_mut().take());
                if let Some(h) = hi {
                    String::from_utf16_lossy(&[h, code])
                } else {
                    return LRESULT(0);
                }
            } else {
                String::from_utf16_lossy(&[code])
            };
            app.doc_mut().insert_str(&s, now_ms(), false);
            app.ensure_caret_visible();
            app.update_title();
            app.caret_visible = true;
            app.redraw();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = SetFocus(hwnd);
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;

            if y < TAB_BAR_H {
                if x >= app.plus_rect.0 && x <= app.plus_rect.1 {
                    app.handle_command(menu::ID_FILE_NEW);
                    return LRESULT(0);
                }
                for (x0, x1, idx) in app.tab_rects.clone() {
                    if x >= x0 && x <= x1 {
                        if x >= x1 - 24.0 {
                            app.close_tab(idx);
                        } else {
                            app.active = idx;
                            app.update_title();
                            app.redraw();
                        }
                        return LRESULT(0);
                    }
                }
                return LRESULT(0);
            }

            let ed_top = app.editor_top();
            let dock_w = app.dock_width();
            let panel_h = app.panel_height();
            let sb_h = if app.focus_mode { 0.0 } else { STATUS_BAR_H };
            let ed_bottom = (app.client_dip().3 - sb_h - panel_h).max(ed_top);

            if panel_h > 0.0 && y >= ed_bottom && y < ed_bottom + panel_h {
                if y < ed_bottom + 24.0 && x > app.client_dip().2 - 80.0 {
                    app.panel_visible = false;
                    app.redraw();
                    return LRESULT(0);
                }
                if y >= ed_bottom + 26.0 {
                    let row_h = 20.0f32;
                    let idx = ((y - (ed_bottom + 26.0) + app.panel_scroll) / row_h) as usize;
                    if let Some(hit) = app.search_hits.get(idx).cloned() {
                        if let Some(ref p) = hit.path {
                            app.open_path(p);
                        }
                        app.doc_mut().move_caret(Pos { line: hit.line, col: 0 }, false);
                        app.ensure_caret_visible();
                        app.redraw();
                    }
                }
                return LRESULT(0);
            }

            if dock_w > 0.0 && x < dock_w && y >= ed_top && y < ed_bottom {
                if y < ed_top + 28.0 {
                    let bw = dock_w / 6.0;
                    app.dock_tab = match (x / bw) as usize {
                        0 => dock::DockTab::Files,
                        1 => dock::DockTab::OpenTabs,
                        2 => dock::DockTab::Outline,
                        3 => dock::DockTab::Bookmarks,
                        4 => dock::DockTab::Snippets,
                        _ => dock::DockTab::Git,
                    };
                    if app.dock_tab == dock::DockTab::Git {
                        app.refresh_git();
                    }
                    app.dock_scroll = 0.0;
                    app.redraw();
                    return LRESULT(0);
                }
                let row_h = 22.0f32;
                let idx = ((y - (ed_top + 28.0) + app.dock_scroll) / row_h) as usize;
                match app.dock_tab {
                    dock::DockTab::Files => {
                        if let Some(entry) = app.tree_entries.get(idx).cloned() {
                            if entry.is_dir {
                                if app.expanded_dirs.contains(&entry.path) {
                                    app.expanded_dirs.remove(&entry.path);
                                } else {
                                    app.expanded_dirs.insert(entry.path);
                                }
                                app.refresh_tree();
                            } else if let Some(s) = entry.path.to_str() {
                                app.open_path(s);
                            }
                            app.redraw();
                        }
                    }
                    dock::DockTab::OpenTabs => {
                        if idx < app.tabs.len() {
                            app.active = idx;
                            app.update_title();
                            app.redraw();
                        }
                    }
                    dock::DockTab::Outline => {
                        let items = dock::extract_outline(&app.doc().lines);
                        if let Some(it) = items.get(idx) {
                            app.doc_mut().move_caret(Pos { line: it.line, col: 0 }, false);
                            app.ensure_caret_visible();
                            app.redraw();
                        }
                    }
                    dock::DockTab::Bookmarks => {
                        let mut bms: Vec<usize> = app.doc().bookmarks.iter().copied().collect();
                        bms.sort_unstable();
                        if let Some(&line) = bms.get(idx) {
                            app.doc_mut().move_caret(Pos { line, col: 0 }, false);
                            app.ensure_caret_visible();
                            app.redraw();
                        }
                    }
                    dock::DockTab::Snippets => {
                        let key = snippets::snippet_key_for_syntax(&app.doc().syntax_name);
                        if let Some(sn) = app.snippets.get(key).and_then(|l| l.get(idx)).cloned() {
                            let sel = app.doc().selected_text();
                            let body = snippets::expand_snippet_body(&sn.body, &sel);
                            app.doc_mut().insert_str(&body, now_ms(), true);
                            app.ensure_caret_visible();
                            app.update_title();
                            app.redraw();
                        }
                    }
                    dock::DockTab::Git => {
                        if let Some(row) = app.git_rows.get(idx).cloned() {
                            match row {
                                GitDockRow::Header(h) if h.contains("点击刷新") => {
                                    app.refresh_git();
                                    app.redraw();
                                }
                                GitDockRow::File(f) => {
                                    app.git_selected_file = Some(f.clone());
                                    if let Some(root) = app.git_state.root.clone() {
                                        let full = root.join(&f.path);
                                        if let Some(s) = full.to_str() {
                                            app.open_path(s);
                                        }
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                }
                return LRESULT(0);
            }

            if y >= ed_top && y < ed_bottom {
                if let Some((sb_x, sb_top, thumb_y, thumb_h, max_scroll)) = app.vscroll_thumb_rect() {
                    if x >= sb_x {
                        if y >= thumb_y && y <= thumb_y + thumb_h {
                            app.dragging_sb = true;
                            app.sb_drag_offset = y - thumb_y;
                            SetCapture(hwnd);
                        } else {
                            let ed_h = app.editor_height();
                            let track_span = (ed_h - thumb_h).max(1.0);
                            let ratio = ((y - sb_top - thumb_h * 0.5) / track_span).clamp(0.0, 1.0);
                            app.doc_mut().scroll_y = ratio * max_scroll;
                            app.redraw();
                        }
                        return LRESULT(0);
                    }
                }
                if x < dock_w + GUTTER_W {
                    let li = app.hit_test_editor(dock_w + GUTTER_W + 6.0, y).line;
                    app.doc_mut().toggle_fold_at(li);
                    app.redraw();
                    return LRESULT(0);
                }
                let pos = app.hit_test_editor(x, y);
                let shift = key_down(VK_SHIFT.0);
                app.doc_mut().move_caret(pos, shift);
                app.dragging = true;
                SetCapture(hwnd);
                app.caret_visible = true;
                app.redraw();
            }
            LRESULT(0)
        }
        WM_LBUTTONDBLCLK => {
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
            if y >= app.editor_top() && x >= app.dock_width() + GUTTER_W {
                let pos = app.hit_test_editor(x, y);
                let line = &app.doc().lines[pos.line];
                let chars: Vec<char> = line.chars().collect();
                let is_w = |c: char| c.is_alphanumeric() || c == '_';
                if pos.col < chars.len() && is_w(chars[pos.col]) {
                    let mut s = pos.col;
                    while s > 0 && is_w(chars[s - 1]) {
                        s -= 1;
                    }
                    let mut e = pos.col + 1;
                    while e < chars.len() && is_w(chars[e]) {
                        e += 1;
                    }
                    let d = app.doc_mut();
                    d.anchor = Pos { line: pos.line, col: s };
                    d.caret = Pos { line: pos.line, col: e };
                    app.redraw();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if app.dragging_sb {
                let scale = (app.dpi / 96.0).max(1.0);
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
                if let Some((_, sb_top, _, thumb_h, max_scroll)) = app.vscroll_thumb_rect() {
                    let ed_h = app.editor_height();
                    let track_span = (ed_h - thumb_h).max(1.0);
                    let ratio = ((y - app.sb_drag_offset - sb_top) / track_span).clamp(0.0, 1.0);
                    app.doc_mut().scroll_y = ratio * max_scroll;
                    app.redraw();
                }
            } else if app.dragging {
                let scale = (app.dpi / 96.0).max(1.0);
                let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
                let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
                let pos = app.hit_test_editor(x, y);
                app.doc_mut().move_caret(pos, true);
                app.ensure_caret_visible();
                app.redraw();
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if app.dragging || app.dragging_sb {
                app.dragging = false;
                app.dragging_sb = false;
                let _ = ReleaseCapture();
            }
            LRESULT(0)
        }
        WM_RBUTTONDOWN => {
            let _ = SetFocus(hwnd);
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);

            if y < TAB_BAR_H {
                for (x0, x1, idx) in app.tab_rects.clone() {
                    if x >= x0 && x <= x1 {
                        app.active = idx;
                        app.update_title();
                        app.redraw();
                        let has_path = app.tabs[idx].path.is_some();
                        if let Some(cmd) = menu::show_tab_context_menu(
                            hwnd,
                            pt.x,
                            pt.y,
                            app.tabs.len(),
                            idx,
                            has_path,
                        ) {
                            app.handle_command(cmd);
                        }
                        break;
                    }
                }
                return LRESULT(0);
            }

            let ed_top = app.editor_top();
            let dock_w = app.dock_width();
            let panel_h = app.panel_height();
            let sb_h = if app.focus_mode { 0.0 } else { STATUS_BAR_H };
            let ed_bottom = (app.client_dip().3 - sb_h - panel_h).max(ed_top);

            if dock_w > 0.0 && x < dock_w && y >= ed_top + 28.0 && y < ed_bottom && app.dock_tab == dock::DockTab::Git {
                let row_h = 22.0f32;
                let idx = ((y - (ed_top + 28.0) + app.dock_scroll) / row_h) as usize;
                if let Some(GitDockRow::File(f)) = app.git_rows.get(idx).cloned() {
                    app.git_selected_file = Some(f.clone());
                    if let Some(cmd) = menu::show_git_context_menu(hwnd, pt.x, pt.y, f.staged, f.untracked) {
                        app.handle_command(cmd);
                    }
                }
                return LRESULT(0);
            }

            if y >= ed_top && y < ed_bottom && x >= dock_w + GUTTER_W {
                if let Some((sb_x, ..)) = app.vscroll_thumb_rect() {
                    if x >= sb_x {
                        return LRESULT(0);
                    }
                }
                let pos = app.hit_test_editor(x, y);
                if !app.doc().pos_in_selection(pos) {
                    app.doc_mut().move_caret(pos, false);
                    app.caret_visible = true;
                    app.redraw();
                }
                let ctx = {
                    let d = app.doc();
                    menu::EditorContextState {
                        has_selection: d.has_selection(),
                        read_only: d.read_only,
                        hex_mode: d.hex_mode,
                        can_undo: d.can_undo(),
                        can_redo: d.can_redo(),
                    }
                };
                if let Some(cmd) = menu::show_editor_context_menu(hwnd, pt.x, pt.y, &ctx) {
                    app.handle_command(cmd);
                }
            }
            LRESULT(0)
        }
        WM_CONTEXTMENU => {
            if lparam.0 == -1 {
                let scale = (app.dpi / 96.0).max(1.0);
                let mut pt = POINT {
                    x: ((app.dock_width() + GUTTER_W + 40.0) * scale) as i32,
                    y: ((app.editor_top() + app.line_h) * scale) as i32,
                };
                let _ = ClientToScreen(hwnd, &mut pt);
                let ctx = {
                    let d = app.doc();
                    menu::EditorContextState {
                        has_selection: d.has_selection(),
                        read_only: d.read_only,
                        hex_mode: d.hex_mode,
                        can_undo: d.can_undo(),
                        can_redo: d.can_redo(),
                    }
                };
                if let Some(cmd) = menu::show_editor_context_menu(hwnd, pt.x, pt.y, &ctx) {
                    app.handle_command(cmd);
                }
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) as i16) as f32 / 120.0;
            if key_down(VK_CONTROL.0) {
                app.set_zoom(app.zoom + if delta > 0.0 { 1 } else { -1 });
                return LRESULT(0);
            }
            let scale = (app.dpi / 96.0).max(1.0);
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = ScreenToClient(hwnd, &mut pt);
            let mx = pt.x as f32 / scale;
            let my = pt.y as f32 / scale;
            let ed_top = app.editor_top();
            let dock_w = app.dock_width();
            let panel_h = app.panel_height();
            let sb_h = if app.focus_mode { 0.0 } else { STATUS_BAR_H };
            let ed_bottom = (app.client_dip().3 - sb_h - panel_h).max(ed_top);

            if dock_w > 0.0 && mx >= 0.0 && mx < dock_w && my >= ed_top && my < ed_bottom {
                app.dock_scroll = (app.dock_scroll - delta * 44.0).max(0.0);
                app.redraw();
            } else if panel_h > 0.0 && my >= ed_bottom && my < ed_bottom + panel_h {
                app.panel_scroll = (app.panel_scroll - delta * 40.0).max(0.0);
                app.redraw();
            } else if key_down(VK_SHIFT.0) {
                let d = app.doc_mut();
                d.scroll_x = (d.scroll_x - delta * 48.0).max(0.0);
                app.redraw();
            } else {
                let lh = app.line_h;
                let max_y = (app.total_content_height() - app.editor_height() * 0.5).max(0.0);
                let d = app.doc_mut();
                d.scroll_y = (d.scroll_y - delta * lh * 3.0).clamp(0.0, max_y);
                app.redraw();
            }
            LRESULT(0)
        }
        WM_VSCROLL | WM_HSCROLL => LRESULT(0),
        WM_DROPFILES => {
            let hdrop = HDROP(wparam.0 as _);
            let count = DragQueryFileW(hdrop, 0xFFFFFFFF, None);
            for i in 0..count {
                let len = DragQueryFileW(hdrop, i, None);
                if len > 0 {
                    let mut buf = vec![0u16; len as usize + 1];
                    DragQueryFileW(hdrop, i, Some(&mut buf));
                    let path = String::from_utf16_lossy(&buf[..len as usize]);
                    app.open_path(&path);
                }
            }
            DragFinish(hdrop);
            LRESULT(0)
        }
        WM_CLOSE => {
            while !app.tabs.is_empty() {
                if app.tabs[0].dirty {
                    app.active = 0;
                    app.redraw();
                    if !app.close_tab(0) {
                        return LRESULT(0);
                    }
                } else if app.tabs.len() > 1 {
                    app.tabs.remove(0);
                } else {
                    break;
                }
            }
            let mut rc = RECT::default();
            if windows::Win32::UI::WindowsAndMessaging::GetWindowRect(hwnd, &mut rc).is_ok() {
                let scale = (app.dpi / 96.0).max(1.0);
                let mut ws = app.app_state.window.clone().unwrap_or_default();
                ws.x = Some(rc.left as f64 / scale as f64);
                ws.y = Some(rc.top as f64 / scale as f64);
                ws.width = Some((rc.right - rc.left) as f64 / scale as f64);
                ws.height = Some((rc.bottom - rc.top) as f64 / scale as f64);
                app.app_state.window = Some(ws);
                app.app_state.save();
            }
            let _ = KillTimer(hwnd, TIMER_CARET);
            let _ = windows::Win32::UI::WindowsAndMessaging::DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EditorApp;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn run_smoke_native() {
    let bundle = ReferenceBundle::load(&ref_dir());
    let mut doc = Document::from_text("smoke.js", Some("smoke.js".into()), "function hello() {\n  return 42;\n}\n", "utf-8", "LF", &bundle);
    doc.insert_str("// test\n", 100, true);
    assert!(doc.dirty);
    assert!(doc.undo());
    assert!(doc.find_next("hello", true));
    assert_eq!(doc.selected_text(), "hello");
    assert_eq!(doc.replace_all("42", "99", true, 200), 1);

    let gbk_in = "第一行中文\r\nsecond line";
    let enc = text::encode(gbk_in, "gbk");
    let dec = text::detect(&enc);
    assert_eq!(dec.encoding, "gbk");
    assert_eq!(dec.text, gbk_in);

    println!(
        "SMOKE_NATIVE {{\"syntaxes\":{},\"themes\":{},\"spans\":{},\"folds\":{},\"gbkSame\":true}}",
        bundle.syntax_names.len(),
        bundle.theme_names.len(),
        doc.spans.iter().map(|s| s.len()).sum::<usize>(),
        doc.fold_list.len()
    );
    println!("SMOKE_NATIVE_OK");
}

fn main() {
    if std::env::var("MINIEDIT_SMOKE_NATIVE").is_ok() {
        run_smoke_native();
        return;
    }

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let hinstance = GetModuleHandleW(None).unwrap_or_default();
        let class_name = w!("MiniEditNativeWnd");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW | CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let st = state::State::load();
        let ws = st.window.unwrap_or_default();
        let w = ws.width.unwrap_or(1180.0) as i32;
        let h = ws.height.unwrap_or(760.0) as i32;

        let title = to_wide("MiniEdit 2.0");
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            class_name,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            ws.x.map(|v| v as i32).unwrap_or(CW_USEDEFAULT),
            ws.y.map(|v| v as i32).unwrap_or(CW_USEDEFAULT),
            w.max(720),
            h.max(460),
            None,
            None,
            hinstance,
            None,
        )
        .expect("窗口创建失败");

        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            if let Some(app) = get_app(hwnd) {
                if app.find.visible && msg.message == WM_KEYDOWN && msg.wParam.0 == 0x0D {
                    app.handle_command(menu::ID_FIND_NEXT);
                    continue;
                }
                if app.find.visible && msg.message == WM_KEYDOWN && msg.wParam.0 == 0x1B {
                    app.hide_find_bar();
                    continue;
                }
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
