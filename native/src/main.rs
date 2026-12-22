#![windows_subsystem = "windows"]

mod bundle;
mod clipboard;
mod dialogs;
mod diff;
mod doc;
mod dock;
mod fold;
mod git;
mod highlight;
mod icons;
mod mac;
mod macro_rec;
mod menu;
mod search;
mod session;
mod snippets;
mod state;
mod text;
mod theme;
mod toolbar;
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
    ID2D1SolidColorBrush, D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_HWND_RENDER_TARGET_PROPERTIES,
    D2D1_PRESENT_OPTIONS_NONE, D2D1_RENDER_TARGET_PROPERTIES, D2D1_ROUNDED_RECT,
    D2D1_TEXT_ANTIALIAS_MODE_CLEARTYPE, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, IDWriteTextLayout,
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_ITALIC,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP,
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
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    EnableWindow, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TrackMouseEvent, TME_LEAVE,
    TRACKMOUSEEVENT, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::Shell::{DragAcceptFiles, DragFinish, DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetCursorPos, GetMessageW,
    GetWindowLongPtrW, GetWindowTextLengthW, GetWindowTextW, KillTimer, LoadCursorW, MoveWindow,
    PostQuitMessage, RegisterClassExW, SendMessageW, SetCursor, SetLayeredWindowAttributes,
    SetTimer, SetWindowLongPtrW, SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage,
    BM_GETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CS_DBLCLKS, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT,
    ES_AUTOHSCROLL, GWLP_USERDATA, GWL_EXSTYLE, GWL_STYLE, HTCLIENT, HWND_TOP, IDC_ARROW,
    IDC_HAND, IDC_IBEAM, LWA_ALPHA, MSG, SWP_FRAMECHANGED, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE,
    WM_CHAR, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU, WM_CREATE, WM_DESTROY, WM_DROPFILES,
    WM_HSCROLL, WM_IME_STARTCOMPOSITION, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MBUTTONDOWN, WM_MOUSEMOVE, WM_MOUSEWHEEL,
    WM_NCMOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN, WM_SETCURSOR, WM_SETFOCUS, WM_SETFONT, WM_SIZE,
    WM_TIMER, WM_VSCROLL, WNDCLASSEXW, WS_BORDER, WS_CHILD, WS_EX_LAYERED, WS_OVERLAPPEDWINDOW,
    WS_TABSTOP,
};

use bundle::{ref_dir, ReferenceBundle};
use doc::{Document, Pos};
use theme::{Rgb, Theme};

const TOOLBAR_H: f32 = toolbar::TOOLBAR_H;
const TAB_BAR_H: f32 = 30.0;
const RULER_H: f32 = 20.0;
const MINIMAP_W: f32 = 72.0;
const STATUS_BAR_H: f32 = 24.0;
const GUTTER_W: f32 = 60.0;
const SCROLLBAR_W: f32 = 15.0;
const HSCROLL_H: f32 = 14.0;
const SB_BTN_H: f32 = 15.0;
const FIND_BAR_H: f32 = 36.0;
const DOCK_W: f32 = 248.0;
const PANEL_H: f32 = 156.0;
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
    macro_repeat_mode: bool,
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
            macro_repeat_mode: false,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SplitMode {
    None,
    Horizontal,
    Vertical,
}

#[derive(Clone, Debug)]
enum StartAction {
    Cmd(usize),
    OpenPath(String),
    NewTemplate(&'static str),
}

struct EditorApp {
    hwnd: HWND,
    d2d: ID2D1Factory,
    dwrite: IDWriteFactory,
    rt: Option<ID2D1HwndRenderTarget>,
    code_fmt: IDWriteTextFormat,
    ui_fmt: IDWriteTextFormat,
    ruler_fmt: IDWriteTextFormat,
    start_title_fmt: IDWriteTextFormat,
    md_badge_fmt: IDWriteTextFormat,
    md_bold_fmt: IDWriteTextFormat,
    md_italic_fmt: IDWriteTextFormat,
    preview_h1_fmt: IDWriteTextFormat,
    preview_h2_fmt: IDWriteTextFormat,
    preview_h3_fmt: IDWriteTextFormat,
    preview_body_fmt: IDWriteTextFormat,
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
    show_toolbar: bool,
    show_tabbar: bool,
    show_statusbar: bool,
    show_ruler: bool,
    show_minimap: bool,
    show_start_page: bool,
    auto_pair: bool,
    split_mode: SplitMode,
    active_pane: usize,
    toolbar_rects: Vec<toolbar::ToolRect>,
    toolbar_seps: Vec<f32>,
    hover_tool_id: Option<usize>,
    hover_tool_tip: String,
    status_hits: Vec<(f32, f32, usize)>,
    bottom_tab: dock::BottomTab,
    output_logs: Vec<String>,
    macro_rec: macro_rec::MacroRecorder,
    replaying_macro: bool,
    ac_visible: bool,
    ac_items: Vec<String>,
    ac_selected: usize,
    ac_prefix_len: usize,
    dragging_minimap: bool,
    start_page_rects: Vec<(f32, f32, f32, f32, StartAction)>,
    hide_single_tab: bool,
    line_spacing_pct: u32,
    tab_size: usize,
    md_preview_visible: bool,
    md_preview_scroll: f32,
    md_toolbar_rects: Vec<toolbar::MdToolRect>,
    hover_md_tool_id: Option<usize>,
    hover_start_idx: Option<usize>,
    tracking_mouse: bool,
    dragging_hscroll: bool,
    hsb_drag_offset: f32,
    max_line_px: f32,
    col_drag_anchor: Option<Pos>,
    find_dlg: Option<Box<dialogs::FindDialogState>>,
    search_opts: search::SearchOptions,
    search_highlights: Vec<(usize, usize, usize)>,
    cursor_history: Vec<(usize, Pos)>,
    cursor_hist_idx: usize,
    last_edit_pos: Option<(usize, Pos)>,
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

        let font_sz = (14.5 + zoom as f32).max(9.0);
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
        let ruler_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                9.5,
                w!("zh-CN"),
            )?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let start_title_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                16.0,
                w!("zh-CN"),
            )?;
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let md_badge_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Segoe UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                11.0,
                w!("zh-CN"),
            )?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let md_bold_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Georgia"),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.5,
                w!("zh-CN"),
            )?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let md_italic_fmt = unsafe {
            let f = dwrite.CreateTextFormat(
                w!("Georgia"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_ITALIC,
                DWRITE_FONT_STRETCH_NORMAL,
                13.5,
                w!("zh-CN"),
            )?;
            let _ = f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER);
            let _ = f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
            f
        };
        let preview_h1_fmt = unsafe {
            dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                21.0,
                w!("zh-CN"),
            )?
        };
        let preview_h2_fmt = unsafe {
            dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                17.0,
                w!("zh-CN"),
            )?
        };
        let preview_h3_fmt = unsafe {
            dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                14.5,
                w!("zh-CN"),
            )?
        };
        let preview_body_fmt = unsafe {
            dwrite.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                13.5,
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

        let show_toolbar = app_state.show_toolbar;
        let show_tabbar = app_state.show_tabbar;
        let show_statusbar = app_state.show_statusbar;
        let show_ruler = app_state.show_ruler;
        let show_minimap = app_state.show_minimap;
        let auto_pair = app_state.auto_pair;
        let hide_single_tab = app_state.hide_single_tab;
        let line_spacing_pct = app_state.line_spacing_pct.clamp(125, 200);
        let tab_size = app_state.tab_size.clamp(2, 8);
        let mut app = Self {
            hwnd,
            d2d,
            dwrite,
            rt: None,
            code_fmt,
            ui_fmt,
            ruler_fmt,
            start_title_fmt,
            md_badge_fmt,
            md_bold_fmt,
            md_italic_fmt,
            preview_h1_fmt,
            preview_h2_fmt,
            preview_h3_fmt,
            preview_body_fmt,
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
            line_h: (font_sz * (line_spacing_pct as f32 / 100.0)).ceil().max(font_sz + 4.0),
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
            show_toolbar,
            show_tabbar,
            show_statusbar,
            show_ruler,
            show_minimap,
            show_start_page: false,
            auto_pair,
            split_mode: SplitMode::None,
            active_pane: 0,
            toolbar_rects: Vec::new(),
            toolbar_seps: Vec::new(),
            hover_tool_id: None,
            hover_tool_tip: String::new(),
            status_hits: Vec::new(),
            bottom_tab: dock::BottomTab::Search,
            output_logs: Vec::new(),
            macro_rec: macro_rec::MacroRecorder::default(),
            replaying_macro: false,
            ac_visible: false,
            ac_items: Vec::new(),
            ac_selected: 0,
            ac_prefix_len: 0,
            dragging_minimap: false,
            start_page_rects: Vec::new(),
            hide_single_tab,
            line_spacing_pct,
            tab_size,
            md_preview_visible: false,
            md_preview_scroll: 0.0,
            md_toolbar_rects: Vec::new(),
            hover_md_tool_id: None,
            hover_start_idx: None,
            tracking_mouse: false,
            dragging_hscroll: false,
            hsb_drag_offset: 0.0,
            max_line_px: 0.0,
            col_drag_anchor: None,
            find_dlg: None,
            search_opts: search::SearchOptions::default(),
            search_highlights: Vec::new(),
            cursor_history: Vec::new(),
            cursor_hist_idx: 0,
            last_edit_pos: None,
        };

        app.init_find_bar();
        app.open_initial_tabs();
        app.refresh_menu();
        app.update_title();
        app.log_output("MiniEdit 2.3.0 就绪。");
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

        let y = self.toolbar_height() + self.md_toolbar_height() + self.tabbar_height() + 6.0;
        let mut x = 10.0;
        let single_input = self.find.goto_mode
            || self.find.find_in_files_mode
            || self.find.goto_anything_mode
            || self.find.git_commit_mode
            || self.find.macro_repeat_mode;
        let ew = if self.find.goto_mode || self.find.macro_repeat_mode {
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
            } else if self.find.macro_repeat_mode {
                "执行次数"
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

            if !self.find.goto_mode
                && !self.find.goto_anything_mode
                && !self.find.git_commit_mode
                && !self.find.macro_repeat_mode
            {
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

    fn ensure_find_dlg(&mut self, replace_mode: bool) {
        if self.find_dlg.is_none() {
            self.find_dlg = dialogs::create_find_dialog(self.hwnd, self.dpi);
        }
        let sel = self.doc().selected_text();
        let prefill = if !sel.is_empty() && !sel.contains('\n') {
            Some(sel)
        } else {
            None
        };
        if let Some(ref mut dlg) = self.find_dlg {
            dlg.set_expanded(replace_mode);
            dlg.focus_query(prefill.as_deref());
            self.search_opts = dlg.read_options();
        }
        self.recompute_search_highlights();
        self.redraw();
    }

    fn recompute_search_highlights(&mut self) {
        let dlg_open = self
            .find_dlg
            .as_ref()
            .map_or(false, |d| unsafe {
                windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(d.hwnd).as_bool()
            });
        if dlg_open && self.search_opts.highlight_all && !self.search_opts.query.is_empty() {
            self.search_highlights = search::find_all_in_lines(&self.doc().lines, &self.search_opts)
                .unwrap_or_default();
        } else {
            self.search_highlights.clear();
        }
    }

    fn record_cursor_history(&mut self) {
        let cur = (self.active, self.doc().caret);
        if self.cursor_history.last() == Some(&cur) {
            return;
        }
        if self.cursor_hist_idx + 1 < self.cursor_history.len() {
            self.cursor_history.truncate(self.cursor_hist_idx + 1);
        }
        self.cursor_history.push(cur);
        if self.cursor_history.len() > 64 {
            self.cursor_history.remove(0);
        }
        self.cursor_hist_idx = self.cursor_history.len().saturating_sub(1);
    }

    fn run_find_dlg_step(&mut self, backward: bool) {
        let Some(ref mut dlg) = self.find_dlg else { return; };
        let opts = dlg.read_options();
        if opts.query.is_empty() {
            return;
        }
        dlg.push_history(&opts.query, &opts.replace);
        self.search_opts = opts.clone();
        let (sel_s, sel_e) = self.doc().selection_range();
        let (fl, fc) = if backward {
            (sel_s.line, sel_s.col)
        } else if self.doc().has_selection() {
            (sel_e.line, sel_e.col)
        } else {
            (self.doc().caret.line, self.doc().caret.col)
        };
        let mut found = search::find_next_pos(&self.doc().lines, fl, fc, backward, &opts).ok().flatten();
        if found.is_none() && opts.continue_next_file && self.tabs.len() > 1 {
            let start_tab = self.active;
            for step in 1..self.tabs.len() {
                let ti = if backward {
                    (start_tab + self.tabs.len() - step) % self.tabs.len()
                } else {
                    (start_tab + step) % self.tabs.len()
                };
                if let Ok(Some(h)) = search::find_next_pos(&self.tabs[ti].lines, 0, 0, backward, &opts) {
                    self.active = ti;
                    found = Some(h);
                    break;
                }
            }
        }
        if let Some((line, sc, ec)) = found {
            self.record_cursor_history();
            let d = self.doc_mut();
            d.anchor = Pos { line, col: sc };
            d.caret = Pos { line, col: ec };
            self.ensure_caret_visible();
            self.update_title();
            self.recompute_search_highlights();
            if opts.close_on_find {
                if let Some(ref dlg) = self.find_dlg {
                    dlg.hide();
                }
            }
            self.redraw();
        } else {
            self.log_output(&format!("未找到 “{}”。", opts.query));
            self.redraw();
        }
    }

    fn run_find_dlg_all(&mut self) {
        let Some(ref mut dlg) = self.find_dlg else { return; };
        let opts = dlg.read_options();
        if opts.query.is_empty() {
            return;
        }
        dlg.push_history(&opts.query, &opts.replace);
        self.search_opts = opts.clone();
        match search::find_all_in_lines(&self.doc().lines, &opts) {
            Ok(hits) => {
                let title = self.doc().title.clone();
                let path = self.doc().path.clone();
                self.search_hits = hits
                    .into_iter()
                    .map(|(l, _, _)| dock::SearchHit {
                        file_name: title.clone(),
                        path: path.clone(),
                        line: l,
                        preview: self.doc().lines.get(l).map(|s| s.trim().chars().take(120).collect()).unwrap_or_default(),
                    })
                    .collect();
                self.panel_visible = true;
                self.bottom_tab = dock::BottomTab::Search;
                self.panel_scroll = 0.0;
                self.log_output(&format!("查找全部 “{}”：共 {} 处匹配。", opts.query, self.search_hits.len()));
                self.recompute_search_highlights();
                self.redraw();
            }
            Err(e) => {
                self.log_output(&e);
            }
        }
    }

    fn run_replace_one(&mut self) {
        let Some(ref mut dlg) = self.find_dlg else { return; };
        let opts = dlg.read_options();
        if opts.query.is_empty() {
            return;
        }
        dlg.push_history(&opts.query, &opts.replace);
        self.search_opts = opts.clone();
        let now = now_ms();
        let sel = self.doc().selected_text();
        if !sel.is_empty() {
            if let Ok((rep, cnt)) = search::replace_all_in_text(&sel, &opts) {
                if cnt > 0 {
                    self.last_edit_pos = Some((self.active, self.doc().caret));
                    self.doc_mut().insert_str(&rep, now, true);
                    self.update_title();
                }
            }
        }
        self.run_find_dlg_step(false);
    }

    fn run_replace_all(&mut self) {
        let Some(ref mut dlg) = self.find_dlg else { return; };
        let opts = dlg.read_options();
        let scope = dlg.read_scope();
        if opts.query.is_empty() {
            return;
        }
        dlg.push_history(&opts.query, &opts.replace);
        self.search_opts = opts.clone();
        let now = now_ms();
        match scope {
            dialogs::ReplaceScope::Selection => {
                let sel = self.doc().selected_text();
                if let Ok((rep, cnt)) = search::replace_all_in_text(&sel, &opts) {
                    if cnt > 0 {
                        self.doc_mut().insert_str(&rep, now, true);
                        self.update_title();
                        self.log_output(&format!("选区内已替换 {} 处。", cnt));
                    }
                }
            }
            dialogs::ReplaceScope::CurrentFile => {
                let full = self.doc().full_text();
                if let Ok((rep, cnt)) = search::replace_all_in_text(&full, &opts) {
                    if cnt > 0 {
                        self.doc_mut().select_all();
                        self.doc_mut().insert_str(&rep, now, true);
                        self.update_title();
                    }
                    self.log_output(&format!("当前文件已替换 {} 处。", cnt));
                }
            }
            dialogs::ReplaceScope::AllOpenFiles => {
                let mut total = 0usize;
                let mut files = 0usize;
                for t in &mut self.tabs {
                    let full = t.full_text();
                    if let Ok((rep, cnt)) = search::replace_all_in_text(&full, &opts) {
                        if cnt > 0 {
                            t.select_all();
                            t.insert_str(&rep, now, true);
                            total += cnt;
                            files += 1;
                        }
                    }
                }
                self.update_title();
                self.log_output(&format!("已在 {} 个打开的文件中替换 {} 处。", files, total));
            }
        }
        self.recompute_search_highlights();
        self.redraw();
    }

    fn show_find_bar(&mut self, replace: bool) {
        self.ensure_find_dlg(replace);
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
        self.refresh_menu();
        self.show_start_page = false;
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
        self.refresh_menu();
        let ext_syn = Path::new(&target)
            .extension()
            .and_then(|e| e.to_str())
            .map(doc::syntax_for_ext);
        let d = &mut self.tabs[idx];
        d.path = Some(target);
        d.title = name;
        d.dirty = false;
        d.mark_saved_lines();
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
        let font_sz = (14.5 + self.zoom as f32).max(9.0);
        self.line_h = (font_sz * (self.line_spacing_pct as f32 / 100.0)).ceil().max(font_sz + 4.0);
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

    fn is_markdown_active(&self) -> bool {
        let d = self.doc();
        let name = d.title.to_lowercase();
        d.syntax_name.eq_ignore_ascii_case("markdown.mac")
            || name.ends_with(".md")
            || name.ends_with(".markdown")
    }

    fn md_toolbar_height(&self) -> f32 {
        if self.show_toolbar && !self.focus_mode && !self.show_start_page && self.is_markdown_active() {
            toolbar::MD_TOOLBAR_H
        } else {
            0.0
        }
    }

    fn hscroll_height(&self) -> f32 {
        if !self.word_wrap && !self.focus_mode && !self.show_start_page {
            HSCROLL_H
        } else {
            0.0
        }
    }

    fn md_preview_width(&self) -> f32 {
        if self.md_preview_visible && !self.focus_mode && !self.show_start_page {
            let (_, _, w, _) = self.client_dip();
            let avail = (w - self.dock_width() - self.minimap_width() - SCROLLBAR_W).max(0.0);
            if avail >= 420.0 {
                (avail * 0.45).clamp(240.0, 620.0)
            } else {
                0.0
            }
        } else {
            0.0
        }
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

    fn toolbar_height(&self) -> f32 {
        if self.show_toolbar && !self.focus_mode { TOOLBAR_H } else { 0.0 }
    }

    fn tabbar_height(&self) -> f32 {
        if !self.show_tabbar || self.focus_mode {
            return 0.0;
        }
        if self.hide_single_tab && self.tabs.len() <= 1 && !self.show_start_page {
            return 0.0;
        }
        TAB_BAR_H
    }

    fn statusbar_height(&self) -> f32 {
        if self.show_statusbar && !self.focus_mode { STATUS_BAR_H } else { 0.0 }
    }

    fn ruler_height(&self) -> f32 {
        if self.show_ruler && !self.focus_mode && !self.show_start_page { RULER_H } else { 0.0 }
    }

    fn minimap_width(&self) -> f32 {
        if self.show_minimap && !self.focus_mode && !self.show_start_page { MINIMAP_W } else { 0.0 }
    }

    fn dock_width(&self) -> f32 {
        if self.dock_visible && !self.focus_mode { DOCK_W } else { 0.0 }
    }

    fn panel_height(&self) -> f32 {
        if self.panel_visible && !self.focus_mode { PANEL_H } else { 0.0 }
    }

    fn editor_top(&self) -> f32 {
        self.toolbar_height()
            + self.md_toolbar_height()
            + self.tabbar_height()
            + if self.find.visible { FIND_BAR_H } else { 0.0 }
            + self.ruler_height()
    }

    fn editor_height(&self) -> f32 {
        let (_, _, _, h) = self.client_dip();
        (h - self.editor_top() - self.statusbar_height() - self.panel_height() - self.hscroll_height())
            .max(self.line_h)
    }

    fn refresh_menu(&self) {
        menu::attach_menu(
            self.hwnd,
            &self.bundle.theme_names,
            &self.bundle.syntax_names,
            &self.app_state.recent,
        );
    }

    fn log_output(&mut self, msg: &str) {
        let ts = tools::local_datetime_str(false, true);
        self.output_logs.push(format!("[{}] {}", ts, msg));
        if self.output_logs.len() > 200 {
            self.output_logs.remove(0);
        }
    }

    fn open_external_url(&mut self, url: &str) {
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .creation_flags(0x0800_0000)
            .spawn();
        self.log_output(&format!("已在浏览器打开：{}", url));
    }

    fn open_web_preview(&mut self) {
        let is_md = self.is_markdown_active();
        let d = self.doc();
        let html = if is_md {
            tools::markdown_to_html(&d.title, &d.lines, self.theme.dark, false)
        } else {
            session::render_preview_html(&d.title, &d.full_text(), false, self.theme.dark)
        };
        let dir = PathBuf::from(r"D:\.temp");
        let _ = std::fs::create_dir_all(&dir);
        let out_path = dir.join("miniedit_preview.html");
        if std::fs::write(&out_path, html.as_bytes()).is_ok() {
            let p = out_path.to_string_lossy().into_owned();
            self.open_external_url(&p);
        }
    }

    fn export_markdown_html(&mut self) {
        let def_name = format!(
            "{}.html",
            self.doc().title.trim_end_matches(".md").trim_end_matches(".markdown")
        );
        if let Some(path) = rfd::FileDialog::new()
            .set_title("导出为 HTML")
            .add_filter("HTML 文件 (*.html)", &["html", "htm"])
            .set_file_name(&def_name)
            .save_file()
        {
            let html = tools::markdown_to_html(&self.doc().title, &self.doc().lines, false, false);
            if std::fs::write(&path, html.as_bytes()).is_ok() {
                self.log_output(&format!("已导出 HTML：{}", path.display()));
                self.open_external_url(&path.to_string_lossy());
            }
        }
    }

    fn open_print_preview(&mut self) {
        let html = if self.is_markdown_active() {
            tools::markdown_to_html(&self.doc().title, &self.doc().lines, false, true)
        } else {
            tools::plain_code_to_print_html(&self.doc().title, &self.doc().lines)
        };
        let dir = PathBuf::from(r"D:\.temp");
        let _ = std::fs::create_dir_all(&dir);
        let out_path = dir.join("miniedit_print.html");
        if std::fs::write(&out_path, html.as_bytes()).is_ok() {
            let p = out_path.to_string_lossy().into_owned();
            self.open_external_url(&p);
        }
    }

    fn open_settings_dialog(&mut self) {
        let theme_idx = self
            .bundle
            .theme_names
            .iter()
            .position(|t| t == &self.theme.name)
            .unwrap_or(0);
        let res = show_settings_dialog(
            self.hwnd,
            &self.bundle.theme_names,
            theme_idx,
            self.zoom,
            self.line_spacing_pct,
            self.tab_size,
            self.hide_single_tab,
            self.show_ruler,
            self.show_minimap,
            self.auto_pair,
            self.app_state.grayscale_aa,
        );
        if let Some(cfg) = res {
            if let Some(name) = self.bundle.theme_names.get(cfg.theme_idx).cloned() {
                self.theme = self.bundle.load_theme(&name);
                self.app_state.theme = name;
            }
            self.line_spacing_pct = cfg.line_spacing_pct.clamp(125, 200);
            self.tab_size = cfg.tab_size.clamp(2, 8);
            self.hide_single_tab = cfg.hide_single_tab;
            self.show_ruler = cfg.show_ruler;
            self.show_minimap = cfg.show_minimap;
            self.auto_pair = cfg.auto_pair;
            self.app_state.line_spacing_pct = self.line_spacing_pct;
            self.app_state.tab_size = self.tab_size;
            self.app_state.hide_single_tab = self.hide_single_tab;
            self.app_state.show_ruler = self.show_ruler;
            self.app_state.show_minimap = self.show_minimap;
            self.app_state.auto_pair = self.auto_pair;
            self.app_state.grayscale_aa = cfg.grayscale_aa;
            self.set_zoom(cfg.zoom);
            self.layout_find_bar();
            self.redraw();
        }
    }

    fn md_wrap_selection(&mut self, prefix: &str, suffix: &str, placeholder: &str) {
        let now = now_ms();
        let sel = self.doc().selected_text();
        let body = if sel.is_empty() { placeholder } else { &sel };
        let rep = format!("{}{}{}", prefix, body, suffix);
        self.doc_mut().insert_str(&rep, now, true);
        self.update_title();
        self.redraw();
    }

    fn save_session_now(&mut self) {
        let tabs: Vec<session::SessionEntry> = self
            .tabs
            .iter()
            .filter_map(|t| {
                t.path.as_ref().map(|p| session::SessionEntry {
                    path: p.clone(),
                    line: t.caret.line,
                    col: t.caret.col,
                })
            })
            .collect();
        let data = session::SessionData {
            tabs,
            active: self.active,
            workspace: self.workspace_dir.as_ref().map(|p| p.to_string_lossy().into_owned()),
        };
        let count = data.tabs.len();
        session::save_session(&data);
        self.log_output(&format!("会话已保存（{} 个文件）。", count));
        self.bottom_tab = dock::BottomTab::Output;
        self.panel_visible = true;
        self.redraw();
    }

    fn restore_session_now(&mut self) {
        let Some(data) = session::load_session() else {
            rfd::MessageDialog::new().set_title("恢复会话").set_description("尚未保存过会话。").show();
            return;
        };
        if let Some(ref ws) = data.workspace {
            let wp = PathBuf::from(ws);
            if wp.exists() {
                self.workspace_dir = Some(wp);
                self.refresh_tree();
                self.refresh_git();
            }
        }
        let mut opened = 0usize;
        for entry in data.tabs {
            if Path::new(&entry.path).is_file() {
                self.open_path(&entry.path);
                let l = entry.line.min(self.doc().lines.len().saturating_sub(1));
                let c = entry.col.min(self.doc().lines[l].chars().count());
                self.doc_mut().move_caret(Pos { line: l, col: c }, false);
                opened += 1;
            }
        }
        self.show_start_page = false;
        self.log_output(&format!("已恢复会话（{} 个文件）。", opened));
        self.redraw();
    }

    fn show_macro_repeat_bar(&mut self) {
        self.find.visible = true;
        self.find.goto_mode = false;
        self.find.find_in_files_mode = false;
        self.find.goto_anything_mode = false;
        self.find.git_commit_mode = false;
        self.find.macro_repeat_mode = true;
        self.find.replace_mode = false;
        unsafe {
            let w = to_wide("2");
            let _ = SetWindowTextW(self.find.find_edit, PCWSTR(w.as_ptr()));
            let _ = SendMessageW(self.find.find_edit, 0x00B1, WPARAM(0), LPARAM(-1));
        }
        self.layout_find_bar();
        unsafe {
            let _ = SetFocus(self.find.find_edit);
        }
        self.redraw();
    }

    fn replay_macro_times(&mut self, times: usize) {
        if self.macro_rec.ops().is_empty() || self.replaying_macro {
            return;
        }
        let ops = self.macro_rec.ops().to_vec();
        self.replaying_macro = true;
        let n = times.clamp(1, 500);
        for _ in 0..n {
            for op in &ops {
                match op {
                    macro_rec::MacroOp::Char(s) => {
                        let ap = self.auto_pair;
                        self.doc_mut().insert_char_with_autopair(s, ap, now_ms());
                    }
                    macro_rec::MacroOp::Key(vk, ctrl, shift, alt) => {
                        let _ = (ctrl, shift, alt);
                        self.handle_key(*vk);
                    }
                    macro_rec::MacroOp::Command(cmd) => {
                        self.handle_command(*cmd);
                    }
                }
            }
        }
        self.replaying_macro = false;
        self.ensure_caret_visible();
        self.update_title();
        self.log_output(&format!("已回放宏 {} 次（共 {} 步）。", n, ops.len()));
        self.redraw();
    }

    fn trigger_autocomplete(&mut self) {
        let Some((_, _, prefix)) = self.doc().word_at(self.doc().caret) else {
            self.ac_visible = false;
            self.redraw();
            return;
        };
        let key = snippets::snippet_key_for_syntax(&self.doc().syntax_name);
        let mut extra = Vec::new();
        if let Some(list) = self.snippets.get(key) {
            for sn in list {
                extra.push(sn.trigger.clone());
            }
        }
        if let Some(map) = self.calltips.get(key) {
            for k in map.keys() {
                extra.push(k.clone());
            }
        }
        let items = self.doc().collect_completions(&prefix, &extra);
        if items.is_empty() {
            self.ac_visible = false;
        } else {
            self.ac_items = items;
            self.ac_selected = 0;
            self.ac_prefix_len = prefix.chars().count();
            self.ac_visible = true;
        }
        self.redraw();
    }

    fn accept_autocomplete(&mut self) {
        if !self.ac_visible {
            return;
        }
        let Some(chosen) = self.ac_items.get(self.ac_selected).cloned() else {
            self.ac_visible = false;
            return;
        };
        let prefix_len = self.ac_prefix_len;
        let d = self.doc_mut();
        let start_col = d.caret.col.saturating_sub(prefix_len);
        d.anchor = Pos { line: d.caret.line, col: start_col };
        d.insert_str(&chosen, now_ms(), true);
        self.ac_visible = false;
        self.ensure_caret_visible();
        self.update_title();
        self.redraw();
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
            let base = (w - self.dock_width() - GUTTER_W - SCROLLBAR_W - self.minimap_width() - self.md_preview_width() - 16.0).max(80.0);
            if self.doc().reading_mode {
                base.min(780.0)
            } else {
                base
            }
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
        let track_top = ed_top + SB_BTN_H;
        let track_h = (ed_h - SB_BTN_H * 2.0).max(24.0);
        let max_scroll = (total_h - ed_h * 0.5).max(1.0);
        let thumb_h = ((ed_h / total_h) * track_h).clamp(24.0, track_h);
        let track_span = (track_h - thumb_h).max(1.0);
        let ratio = (self.doc().scroll_y / max_scroll).clamp(0.0, 1.0);
        let thumb_y = track_top + ratio * track_span;
        Some((w - SCROLLBAR_W, ed_top, thumb_y, thumb_h, max_scroll))
    }

    fn hscroll_thumb_rect(&self) -> Option<(f32, f32, f32, f32, f32)> {
        let hs_h = self.hscroll_height();
        if hs_h <= 0.0 {
            return None;
        }
        let (_, _, w, h) = self.client_dip();
        let dock_w = self.dock_width();
        let ed_right = (w - SCROLLBAR_W - self.minimap_width() - self.md_preview_width()).max(dock_w + GUTTER_W + 40.0);
        let x_start = dock_w + GUTTER_W;
        let bar_w = (ed_right - x_start).max(60.0);
        let max_x = (self.max_line_px - (bar_w - 24.0)).max(0.0);
        let track_x = x_start + SB_BTN_H;
        let track_w = (bar_w - SB_BTN_H * 2.0).max(24.0);
        let total_w = self.max_line_px.max(bar_w);
        let thumb_w = ((bar_w / total_w) * track_w).clamp(28.0, track_w);
        let span = (track_w - thumb_w).max(1.0);
        let ratio = if max_x > 0.0 { (self.doc().scroll_x / max_x).clamp(0.0, 1.0) } else { 0.0 };
        let thumb_x = track_x + ratio * span;
        let top = (h - self.statusbar_height() - self.panel_height() - hs_h).max(0.0);
        Some((x_start, top, thumb_x, thumb_w, max_x))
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
                if style.underline {
                    unsafe {
                        let _ = layout.SetUnderline(true, range);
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
        let tb_h = self.toolbar_height();
        let md_tb_h = self.md_toolbar_height();
        let tab_h = self.tabbar_height();
        let rl_h = self.ruler_height();
        let mm_w = self.minimap_width();
        let pv_w = self.md_preview_width();
        let hs_h = self.hscroll_height();
        let dock_w = self.dock_width();
        let panel_h = self.panel_height();
        let ed_top = self.editor_top();
        let sb_h = self.statusbar_height();
        let ed_bottom = (h - sb_h - panel_h - hs_h).max(ed_top);
        let editor_right = (w - SCROLLBAR_W - mm_w - pv_w).max(dock_w + GUTTER_W + 40.0);
        let conflict_count = git::scan_conflicts(&self.doc().lines).len();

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
        let sel_word = if self.highlight_sel && has_sel {
            let s = self.doc().selected_text();
            if !s.trim().is_empty() && !s.contains('\n') && s.len() <= 128 {
                Some(s)
            } else {
                None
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
            if let Some(ref lay) = layout {
                if has_sel && li >= sel_start.line && li <= sel_end.line {
                    let c0 = if li == sel_start.line { sel_start.col } else { 0 };
                    let c1 = if li == sel_end.line { sel_end.col } else { line.chars().count() };
                    let u0 = char_col_to_utf16(line, c0);
                    let u1 = char_col_to_utf16(line, c1);
                    if u1 > u0 {
                        if let Ok(sf_brush) = unsafe { rt.CreateSolidColorBrush(&c_color(self.theme.sel_fg), None) } {
                            unsafe {
                                let _ = lay.SetDrawingEffect(
                                    &sf_brush,
                                    DWRITE_TEXT_RANGE { startPosition: u0, length: u1 - u0 },
                                );
                            }
                        }
                    }
                }
            }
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
            let b_brace = mk_brush(self.theme.found.with_alpha(0.32));
            let same_fill_col = if self.theme.dark {
                Rgb::from_hex("#5E521C").unwrap().with_alpha(0.88)
            } else if self.theme.found.luminance() > 0.7 {
                self.theme.found.with_alpha(0.95)
            } else {
                Rgb::from_hex("#FFFF80").unwrap().with_alpha(0.95)
            };
            let same_border_col = if self.theme.dark {
                Rgb::from_hex("#C8A832").unwrap()
            } else {
                Rgb::from_hex("#D4B420").unwrap()
            };
            let b_same_fill = mk_brush(same_fill_col);
            let b_same_border = mk_brush(same_border_col);
            let b_active_blend = mk_brush(self.theme.active_line.with_alpha(0.38));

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

            let mut max_w_seen = 0.0f32;
            for (vy, row_h, li, layout_opt) in &line_layouts {
                let y = ed_top + *vy - scroll_y;
                if let Some(ref lay) = layout_opt {
                    let mut m = Default::default();
                    if lay.GetMetrics(&mut m).is_ok() {
                        if m.widthIncludingTrailingWhitespace > max_w_seen {
                            max_w_seen = m.widthIncludingTrailingWhitespace;
                        }
                    }
                }

                if *li == caret.line {
                    if let Some(ref br) = b_active {
                        rt.FillRectangle(
                            &D2D_RECT_F {
                                left: dock_w + GUTTER_W,
                                top: y,
                                right: editor_right,
                                bottom: y + *row_h,
                            },
                            br,
                        );
                    }
                }

                // 行号、修改状态条、书签与折叠图标
                if let Some(ref gf) = b_gutter_fg {
                    let st = self.tabs[self.active].line_state.get(*li).copied().unwrap_or(0);
                    if st == 1 || st == 2 {
                        let st_col = if st == 1 {
                            Rgb { r: 0.95, g: 0.62, b: 0.20, a: 0.95 }
                        } else {
                            Rgb { r: 0.25, g: 0.72, b: 0.42, a: 0.90 }
                        };
                        if let Some(ref stb) = mk_brush(st_col) {
                            rt.FillRectangle(
                                &D2D_RECT_F {
                                    left: dock_w + GUTTER_W - 3.0,
                                    top: y,
                                    right: dock_w + GUTTER_W,
                                    bottom: y + *row_h,
                                },
                                stb,
                            );
                        }
                    }
                    if self.tabs[self.active].bookmarks.contains(li) {
                        if let Some(ref bm) = mk_brush(self.theme.bookmark_fg) {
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
                        icons::draw_fold_chevron(
                            &self.d2d,
                            &rt,
                            dock_w + GUTTER_W - 9.5,
                            y + self.line_h * 0.5,
                            is_collapsed,
                            self.theme.dark,
                        );
                    }
                    // 自动换行续行装订线小圆点提示
                    if self.word_wrap && *row_h > self.line_h * 1.3 {
                        let sub_lines = ((*row_h / self.line_h).round() as usize).max(1);
                        for k in 1..sub_lines {
                            rt.FillEllipse(
                                &D2D1_ELLIPSE {
                                    point: D2D_POINT_2F {
                                        x: dock_w + GUTTER_W - 22.0,
                                        y: y + k as f32 * self.line_h + self.line_h * 0.55,
                                    },
                                    radiusX: 1.3,
                                    radiusY: 1.3,
                                },
                                gf,
                            );
                        }
                    }
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(
                        D2D_POINT_2F { x: dock_w + GUTTER_W - 0.5, y: ed_top },
                        D2D_POINT_2F { x: dock_w + GUTTER_W - 0.5, y: ed_bottom },
                        bd,
                        1.0,
                        None,
                    );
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

                // 语法 Token 独立背景色块（如 Highlight2 珊瑚橙底白字）
                if let Some(ref layout) = layout_opt {
                    let line_str = &self.tabs[self.active].lines[*li];
                    if let Some(line_spans) = self.tabs[self.active].spans.get(*li) {
                        for sp in line_spans {
                            let idx = sp.color.clamp(0, 63) as usize;
                            if let Some(tbg) = self.theme.tokens[idx].bg {
                                let u0 = byte_to_utf16(line_str, sp.start);
                                let u1 = byte_to_utf16(line_str, sp.end);
                                if u1 > u0 {
                                    if let Some(ref tbb) = mk_brush(tbg) {
                                        let mut metrics_buf = vec![DWRITE_HIT_TEST_METRICS::default(); 16];
                                        let mut actual = 0u32;
                                        let _ = layout.HitTestTextRange(u0, u1 - u0, 0.0, 0.0, Some(&mut metrics_buf), &mut actual);
                                        for m in metrics_buf.iter().take(actual as usize) {
                                            let l = (dock_w + GUTTER_W + 6.0 + m.left - scroll_x).max(dock_w + GUTTER_W);
                                            let r = (dock_w + GUTTER_W + 6.0 + m.left + m.width - scroll_x).max(dock_w + GUTTER_W);
                                            if r > l {
                                                let rect = D2D_RECT_F {
                                                    left: l - 0.5,
                                                    top: y + m.top + 1.0,
                                                    right: r + 0.5,
                                                    bottom: y + m.top + m.height - 1.0,
                                                };
                                                rt.FillRectangle(&rect, tbb);
                                                if *li == caret.line {
                                                    if let Some(ref ab) = b_active_blend {
                                                        rt.FillRectangle(&rect, ab);
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // 查找对话框「高亮匹配(H)」实时全篇亮黄圆角框高亮
                if !self.search_highlights.is_empty() {
                    if let (Some(ref layout), Some(ref fb), Some(ref eb)) = (layout_opt, &b_same_fill, &b_same_border) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        for &(hl_line, c0, c1) in &self.search_highlights {
                            if hl_line != *li || c1 <= c0 {
                                continue;
                            }
                            let is_active_sel = has_sel
                                && sel_start.line == *li
                                && sel_end.line == *li
                                && sel_start.col == c0
                                && sel_end.col == c1;
                            if is_active_sel {
                                continue;
                            }
                            let u0 = char_col_to_utf16(line_str, c0);
                            let u1 = char_col_to_utf16(line_str, c1);
                            if u1 > u0 {
                                let mut metrics_buf = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
                                let mut actual = 0u32;
                                let _ = layout.HitTestTextRange(u0, u1 - u0, 0.0, 0.0, Some(&mut metrics_buf), &mut actual);
                                for m in metrics_buf.iter().take(actual as usize) {
                                    let l = (dock_w + GUTTER_W + 6.0 + m.left - scroll_x).max(dock_w + GUTTER_W);
                                    let r = (dock_w + GUTTER_W + 6.0 + m.left + m.width - scroll_x).max(dock_w + GUTTER_W);
                                    if r > l {
                                        let rr = D2D1_ROUNDED_RECT {
                                            rect: D2D_RECT_F {
                                                left: l - 1.0,
                                                top: y + m.top + 1.0,
                                                right: r + 1.0,
                                                bottom: y + m.top + m.height - 1.0,
                                            },
                                            radiusX: 2.0,
                                            radiusY: 2.0,
                                        };
                                        rt.FillRoundedRectangle(&rr, fb);
                                        rt.DrawRoundedRectangle(&rr, eb, 1.0, None);
                                    }
                                }
                            }
                        }
                    }
                }

                // 选中词全篇亮黄圆角框高亮（精确支持自动换行与跳过当前选区）
                if let Some(ref sw) = sel_word {
                    if let (Some(ref layout), Some(ref fb), Some(ref eb)) = (layout_opt, &b_same_fill, &b_same_border) {
                        let line_str = &self.tabs[self.active].lines[*li];
                        let mut pos = 0usize;
                        while let Some(found) = line_str[pos..].find(sw.as_str()) {
                            let bs = pos + found;
                            let be = bs + sw.len();
                            let c0 = line_str[..bs].chars().count();
                            let c1 = line_str[..be].chars().count();
                            let is_active_sel = has_sel
                                && sel_start.line == *li
                                && sel_end.line == *li
                                && sel_start.col == c0
                                && sel_end.col == c1;
                            if !is_active_sel {
                                let u0 = byte_to_utf16(line_str, bs);
                                let u1 = byte_to_utf16(line_str, be);
                                if u1 > u0 {
                                    let mut metrics_buf = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
                                    let mut actual = 0u32;
                                    let _ = layout.HitTestTextRange(u0, u1 - u0, 0.0, 0.0, Some(&mut metrics_buf), &mut actual);
                                    for m in metrics_buf.iter().take(actual as usize) {
                                        let l = (dock_w + GUTTER_W + 6.0 + m.left - scroll_x).max(dock_w + GUTTER_W);
                                        let r = (dock_w + GUTTER_W + 6.0 + m.left + m.width - scroll_x).max(dock_w + GUTTER_W);
                                        if r > l {
                                            let rr = D2D1_ROUNDED_RECT {
                                                rect: D2D_RECT_F {
                                                    left: l - 1.0,
                                                    top: y + m.top + 1.0,
                                                    right: r + 1.0,
                                                    bottom: y + m.top + m.height - 1.0,
                                                },
                                                radiusX: 2.0,
                                                radiusY: 2.0,
                                            };
                                            rt.FillRoundedRectangle(&rr, fb);
                                            rt.DrawRoundedRectangle(&rr, eb, 1.0, None);
                                        }
                                    }
                                }
                            }
                            pos = be;
                        }
                    }
                }

                // 8 色自定义用户标记高亮
                if !self.tabs[self.active].user_markers.is_empty() {
                    if let Some(ref layout) = layout_opt {
                        let line_str = &self.tabs[self.active].lines[*li];
                        for (mw, cidx) in self.tabs[self.active].user_markers.clone() {
                            if mw.is_empty() {
                                continue;
                            }
                            let (hbg, _) = self.theme.highlights[cidx.min(7)];
                            if let Some(ref hb) = mk_brush(hbg.with_alpha(0.70)) {
                                let mut pos = 0usize;
                                while let Some(found) = line_str[pos..].find(mw.as_str()) {
                                    let bs = pos + found;
                                    let be = bs + mw.len();
                                    let u0 = byte_to_utf16(line_str, bs);
                                    let u1 = byte_to_utf16(line_str, be);
                                    if u1 > u0 {
                                        let mut metrics_buf = vec![DWRITE_HIT_TEST_METRICS::default(); 8];
                                        let mut actual = 0u32;
                                        let _ = layout.HitTestTextRange(u0, u1 - u0, 0.0, 0.0, Some(&mut metrics_buf), &mut actual);
                                        for m in metrics_buf.iter().take(actual as usize) {
                                            rt.FillRectangle(
                                                &D2D_RECT_F {
                                                    left: (dock_w + GUTTER_W + 6.0 + m.left - scroll_x).max(dock_w + GUTTER_W),
                                                    top: y + m.top + 1.0,
                                                    right: (dock_w + GUTTER_W + 6.0 + m.left + m.width - scroll_x).max(dock_w + GUTTER_W),
                                                    bottom: y + m.top + m.height - 1.0,
                                                },
                                                hb,
                                            );
                                        }
                                    }
                                    pos = be;
                                }
                            }
                        }
                    }
                }

                // 选区背景（紧贴文本绘制之前，确保深蓝底压在当前行与所有彩色块之上）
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

                // URL / mailto 下划线高亮（Ctrl+点击可在浏览器打开）
                if let (Some(ref layout), Some(ref ub)) = (layout_opt, mk_brush(self.theme.url_fg)) {
                    let line_str = &self.tabs[self.active].lines[*li];
                    for (bs, be, _) in Document::find_url_spans(line_str) {
                        let c0 = line_str[..bs].chars().count();
                        let c1 = line_str[..be].chars().count();
                        let mut ux0 = 0.0f32;
                        let mut ux1 = 0.0f32;
                        let mut dy0 = 0.0f32;
                        let mut dy1 = 0.0f32;
                        let mut m = DWRITE_HIT_TEST_METRICS::default();
                        let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, c0), false, &mut ux0, &mut dy0, &mut m);
                        let _ = layout.HitTestTextPosition(char_col_to_utf16(line_str, c1), false, &mut ux1, &mut dy1, &mut m);
                        if ux1 > ux0 && (dy1 - dy0).abs() < 2.0 {
                            let ly = y + dy0 + self.line_h - 2.5;
                            rt.DrawLine(
                                D2D_POINT_2F { x: (dock_w + GUTTER_W + 6.0 + ux0 - scroll_x).max(dock_w + GUTTER_W), y: ly },
                                D2D_POINT_2F { x: (dock_w + GUTTER_W + 6.0 + ux1 - scroll_x).max(dock_w + GUTTER_W), y: ly },
                                ub,
                                1.0,
                                None,
                            );
                        }
                    }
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

                // 光标（主光标 + 多光标；覆写模式绘制块状光标）
                let is_extra = self.tabs[self.active].extra_carets.iter().any(|p| p.line == *li);
                if (*li == caret.line || is_extra) && self.caret_visible {
                    let is_ovr = self.tabs[self.active].overwrite_mode;
                    let c_brush = if is_ovr {
                        mk_brush(self.theme.caret.with_alpha(0.42))
                    } else {
                        b_caret.clone()
                    };
                    if let (Some(ref layout), Some(ref cb)) = (layout_opt, &c_brush) {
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
                                let cw = if is_ovr { 8.5 } else { 1.8 };
                                rt.FillRectangle(
                                    &D2D_RECT_F {
                                        left: draw_x,
                                        top: y + cy + 1.0,
                                        right: draw_x + cw,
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
            if !self.word_wrap {
                self.max_line_px = max_w_seen + 80.0;
            }

            // 1.05 内置分屏 Markdown 实时渲染预览窗格
            if pv_w > 0.0 {
                let px0 = w - SCROLLBAR_W - mm_w - pv_w;
                let px1 = w - SCROLLBAR_W - mm_w;
                let pv_bg = if self.theme.dark {
                    Rgb::from_hex("#1B1D21").unwrap()
                } else {
                    Rgb::from_hex("#FFFFFF").unwrap()
                };
                if let Some(ref pbg) = mk_brush(pv_bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: px0, top: ed_top, right: px1, bottom: ed_bottom }, pbg);
                }
                let hdr_h = 24.0;
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: px0, top: ed_top, right: px1, bottom: ed_top + hdr_h }, ch);
                }
                if let Some(ref fg) = b_fg {
                    let hlbl = to_wide("实时预览 (Markdown)");
                    rt.DrawText(&hlbl[..hlbl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: px0 + 10.0, top: ed_top + 4.0, right: px1 - 110.0, bottom: ed_top + hdr_h }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    let actions = to_wide("外部  导出  ×");
                    rt.DrawText(&actions[..actions.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: px1 - 98.0, top: ed_top + 4.0, right: px1 - 8.0, bottom: ed_top + hdr_h }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: px0, y: ed_top }, D2D_POINT_2F { x: px0, y: ed_bottom }, bd, 1.0, None);
                    rt.DrawLine(D2D_POINT_2F { x: px0, y: ed_top + hdr_h }, D2D_POINT_2F { x: px1, y: ed_top + hdr_h }, bd, 1.0, None);
                }
                rt.PushAxisAlignedClip(&D2D_RECT_F { left: px0 + 1.0, top: ed_top + hdr_h + 1.0, right: px1, bottom: ed_bottom }, Default::default());
                let code_bg_c = if self.theme.dark { Rgb::from_hex("#2D3139").unwrap() } else { Rgb::from_hex("#F3F4F6").unwrap() };
                let accent_c = if self.theme.dark { Rgb::from_hex("#58A6FF").unwrap() } else { Rgb::from_hex("#2563EB").unwrap() };
                let pv_text_w = (px1 - px0 - 32.0).max(80.0);
                let mut py = ed_top + hdr_h + 14.0 - self.md_preview_scroll;
                let mut in_code = false;
                let lines_clone = self.tabs[self.active].lines.clone();
                let mut i = 0usize;
                while i < lines_clone.len() {
                    let ln = &lines_clone[i];
                    let tr = ln.trim_start();
                    if tr.starts_with("```") || tr.starts_with("~~~") {
                        in_code = !in_code;
                        py += 6.0;
                        i += 1;
                        continue;
                    }
                    if in_code {
                        if let Some(ref cb) = mk_brush(code_bg_c) {
                            rt.FillRectangle(&D2D_RECT_F { left: px0 + 14.0, top: py, right: px1 - 14.0, bottom: py + 20.0 }, cb);
                        }
                        if let Some(ref fg) = b_fg {
                            let wl = to_wide(ln);
                            rt.DrawText(&wl[..wl.len() - 1], &self.code_fmt, &D2D_RECT_F { left: px0 + 20.0, top: py + 1.0, right: px1 - 20.0, bottom: py + 20.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                        py += 20.0;
                        i += 1;
                        continue;
                    }
                    if tr.is_empty() {
                        py += 8.0;
                        i += 1;
                        continue;
                    }
                    if tr == "---" || tr == "***" || tr == "* * *" {
                        if let Some(ref bd) = b_border {
                            rt.DrawLine(D2D_POINT_2F { x: px0 + 16.0, y: py + 6.0 }, D2D_POINT_2F { x: px1 - 16.0, y: py + 6.0 }, bd, 1.0, None);
                        }
                        py += 14.0;
                        i += 1;
                        continue;
                    }
                    if tr.starts_with('#') {
                        let lv = tr.chars().take_while(|&c| c == '#').count();
                        if (1..=6).contains(&lv) && (tr.len() == lv || tr[lv..].starts_with(' ')) {
                            let txt = tr[lv..].trim();
                            let fmt = match lv {
                                1 => &self.preview_h1_fmt,
                                2 => &self.preview_h2_fmt,
                                _ => &self.preview_h3_fmt,
                            };
                            let hh = match lv { 1 => 34.0, 2 => 28.0, _ => 24.0 };
                            if let Some(ref fg) = b_fg {
                                let wl = to_wide(txt);
                                rt.DrawText(&wl[..wl.len() - 1], fmt, &D2D_RECT_F { left: px0 + 16.0, top: py, right: px1 - 16.0, bottom: py + hh }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                            if lv <= 2 {
                                if let Some(ref bd) = b_border {
                                    rt.DrawLine(D2D_POINT_2F { x: px0 + 16.0, y: py + hh - 2.0 }, D2D_POINT_2F { x: px1 - 16.0, y: py + hh - 2.0 }, bd, 1.0, None);
                                }
                            }
                            py += hh + 6.0;
                            i += 1;
                            continue;
                        }
                    }
                    if tr.starts_with('|') {
                        let cells = tools::split_md_cells(ln);
                        if !tools::is_md_delim_row(ln) && !cells.is_empty() {
                            let cw = (pv_text_w / cells.len() as f32).max(40.0);
                            for (ci, c) in cells.iter().enumerate() {
                                let cx0 = px0 + 16.0 + ci as f32 * cw;
                                if let Some(ref bd) = b_border {
                                    rt.DrawRectangle(&D2D_RECT_F { left: cx0, top: py, right: cx0 + cw, bottom: py + 24.0 }, bd, 1.0, None);
                                }
                                if let Some(ref fg) = b_fg {
                                    let wl = to_wide(&c.trim().replace("**", "").replace('`', ""));
                                    rt.DrawText(&wl[..wl.len() - 1], &self.preview_body_fmt, &D2D_RECT_F { left: cx0 + 6.0, top: py + 3.0, right: cx0 + cw - 4.0, bottom: py + 22.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                                }
                            }
                            py += 24.0;
                        }
                        i += 1;
                        continue;
                    }
                    if tr.starts_with('>') {
                        if let Some(ref ab) = mk_brush(accent_c) {
                            rt.FillRectangle(&D2D_RECT_F { left: px0 + 16.0, top: py + 2.0, right: px0 + 19.0, bottom: py + 20.0 }, ab);
                        }
                        if let Some(ref fg) = b_fg {
                            let wl = to_wide(&tr.trim_start_matches('>').trim_start().replace("**", "").replace('`', ""));
                            rt.DrawText(&wl[..wl.len() - 1], &self.preview_body_fmt, &D2D_RECT_F { left: px0 + 26.0, top: py, right: px1 - 16.0, bottom: py + 22.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                        py += 24.0;
                        i += 1;
                        continue;
                    }
                    let clean = ln.replace("**", "").replace('`', "");
                    let display = if let Some(r) = clean.trim_start().strip_prefix("- [x] ") {
                        format!("☑ {}", r)
                    } else if let Some(r) = clean.trim_start().strip_prefix("- [ ] ") {
                        format!("☐ {}", r)
                    } else if let Some(r) = clean.trim_start().strip_prefix("- ") {
                        format!("• {}", r)
                    } else {
                        clean
                    };
                    let wl16: Vec<u16> = display.encode_utf16().collect();
                    let mut ph = 22.0f32;
                    if let Ok(tl) = self.dwrite.CreateTextLayout(&wl16, &self.preview_body_fmt, pv_text_w, 400.0) {
                        let mut m = Default::default();
                        if tl.GetMetrics(&mut m).is_ok() {
                            ph = (m.height + 6.0).max(22.0);
                        }
                        if py + ph >= ed_top && py <= ed_bottom {
                            if let Some(ref fg) = b_fg {
                                rt.DrawTextLayout(D2D_POINT_2F { x: px0 + 16.0, y: py }, &tl, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP);
                            }
                        }
                    }
                    py += ph;
                    i += 1;
                }
                rt.PopAxisAlignedClip();
            }

            // 分屏副视口（水平上下 / 垂直左右分屏，独立滚动浏览同一文档）
            if self.split_mode != SplitMode::None && !self.show_start_page {
                let (sx0, sy0, sx1, sy1) = match self.split_mode {
                    SplitMode::Vertical => {
                        let mid = (dock_w + editor_right) * 0.5;
                        (mid, ed_top, editor_right, ed_bottom)
                    }
                    SplitMode::Horizontal => {
                        let mid = (ed_top + ed_bottom) * 0.5;
                        (dock_w, mid, editor_right, ed_bottom)
                    }
                    SplitMode::None => (0.0, 0.0, 0.0, 0.0),
                };
                if let Some(ref bg_b) = mk_brush(self.theme.bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: sx0, top: sy0, right: sx1, bottom: sy1 }, bg_b);
                }
                rt.PushAxisAlignedClip(&D2D_RECT_F { left: sx0, top: sy0, right: sx1, bottom: sy1 }, Default::default());
                let sp_scroll = self.doc().split_scroll_y;
                let sp_vis = self.doc().visible_rows();
                let mut row_idx = 0usize;
                let first = (sp_scroll / self.line_h).floor().max(0.0) as usize;
                for &li in sp_vis.iter().skip(first) {
                    let ry = sy0 + 18.0 + row_idx as f32 * self.line_h;
                    if ry > sy1 {
                        break;
                    }
                    if let Some(ref gf) = b_gutter_fg {
                        let ln = to_wide(&format!("{:>4}", li + 1));
                        rt.DrawText(&ln[..ln.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: sx0 + 4.0, top: ry, right: sx0 + 42.0, bottom: ry + self.line_h }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                    if let Some(ref fg) = b_fg {
                        let lt = to_wide(&self.tabs[self.active].lines[li]);
                        rt.DrawText(&lt[..lt.len() - 1], &self.code_fmt, &D2D_RECT_F { left: sx0 + 48.0, top: ry, right: sx1 - 6.0, bottom: ry + self.line_h }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                    row_idx += 1;
                }
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: sx0, top: sy0, right: sx1, bottom: sy0 + 18.0 }, ch);
                }
                if let Some(ref gf) = b_gutter_fg {
                    let hdr = to_wide(if self.active_pane == 1 { "分屏视图（当前滚轮焦点）" } else { "分屏视图（点击切换滚轮焦点）" });
                    rt.DrawText(&hdr[..hdr.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: sx0 + 8.0, top: sy0 + 1.0, right: sx1 - 6.0, bottom: sy0 + 18.0 }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
                rt.PopAxisAlignedClip();
                if let Some(ref bd) = b_border {
                    if self.split_mode == SplitMode::Vertical {
                        rt.DrawLine(D2D_POINT_2F { x: sx0, y: sy0 }, D2D_POINT_2F { x: sx0, y: sy1 }, bd, 2.0, None);
                    } else {
                        rt.DrawLine(D2D_POINT_2F { x: sx0, y: sy0 }, D2D_POINT_2F { x: sx1, y: sy0 }, bd, 2.0, None);
                    }
                }
            }

            // 1.1 开始页绘制（清爽左对齐图标 + 蓝字链接风格）
            self.start_page_rects.clear();
            if self.show_start_page {
                let sp_bg = if self.theme.dark {
                    Rgb::from_hex("#1E1F22").unwrap()
                } else {
                    Rgb::from_hex("#F4F6F9").unwrap()
                };
                let link_col = if self.theme.dark {
                    Rgb::from_hex("#58A6FF").unwrap()
                } else {
                    Rgb::from_hex("#0066CC").unwrap()
                };
                let hover_bg = if self.theme.dark {
                    Rgb::from_hex("#2B3038").unwrap()
                } else {
                    Rgb::from_hex("#E3ECF7").unwrap()
                };
                if let Some(ref bg_b) = mk_brush(sp_bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: dock_w, top: ed_top, right: w, bottom: ed_bottom }, bg_b);
                }
                let ox = dock_w + 56.0;
                let mut oy = ed_top + 42.0;
                if let Some(ref fg) = b_fg {
                    let title = to_wide("开始");
                    rt.DrawText(&title[..title.len() - 1], &self.start_title_fmt, &D2D_RECT_F { left: ox, top: oy, right: ox + 200.0, bottom: oy + 28.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
                oy += 38.0;
                let main_links: [(&str, icons::IconKind, StartAction); 3] = [
                    ("新建文件", icons::IconKind::New, StartAction::Cmd(menu::ID_FILE_NEW)),
                    ("打开文件...", icons::IconKind::Open, StartAction::Cmd(menu::ID_FILE_OPEN)),
                    ("打开文件夹...", icons::IconKind::OpenFolder, StartAction::Cmd(menu::ID_FILE_OPEN_WORKSPACE)),
                ];
                let lb = mk_brush(link_col);
                let hb = mk_brush(hover_bg);
                for (lbl, ic, act) in main_links {
                    let idx = self.start_page_rects.len();
                    let row_w = 210.0;
                    let row_h = 28.0;
                    if self.hover_start_idx == Some(idx) {
                        if let Some(ref hbr) = hb {
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: ox - 6.0, top: oy - 2.0, right: ox + row_w, bottom: oy + row_h - 2.0 }, radiusX: 4.0, radiusY: 4.0 }, hbr);
                        }
                    }
                    icons::draw_icon(&self.d2d, &rt, ic, ox + 10.0, oy + 12.0, self.theme.dark, false);
                    if let Some(ref br) = lb {
                        let wl = to_wide(lbl);
                        rt.DrawText(&wl[..wl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: ox + 28.0, top: oy + 4.0, right: ox + row_w, bottom: oy + row_h }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                    self.start_page_rects.push((ox - 6.0, oy - 2.0, ox + row_w, oy + row_h - 2.0, act));
                    oy += 34.0;
                }
                oy += 6.0;
                let sub_links: [(&str, StartAction); 9] = [
                    ("设置", StartAction::Cmd(menu::ID_TOOLS_SETTINGS)),
                    ("切换深色 / 浅色外观", StartAction::Cmd(menu::ID_VIEW_TOGGLE_DARK)),
                    ("恢复上次会话", StartAction::Cmd(menu::ID_SESSION_RESTORE)),
                    ("HTML", StartAction::NewTemplate("html.mac")),
                    ("PHP", StartAction::NewTemplate("php.mac")),
                    ("Java", StartAction::NewTemplate("java.mac")),
                    ("Markdown", StartAction::NewTemplate("markdown.mac")),
                    ("C/C++", StartAction::NewTemplate("cpp.mac")),
                    ("JSON", StartAction::NewTemplate("json.mac")),
                ];
                for (lbl, act) in sub_links {
                    let idx = self.start_page_rects.len();
                    let row_w = 180.0;
                    let row_h = 25.0;
                    if self.hover_start_idx == Some(idx) {
                        if let Some(ref hbr) = hb {
                            rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: ox + 20.0, top: oy, right: ox + 20.0 + row_w, bottom: oy + row_h }, radiusX: 4.0, radiusY: 4.0 }, hbr);
                        }
                    }
                    if let Some(ref br) = lb {
                        let wl = to_wide(lbl);
                        rt.DrawText(&wl[..wl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: ox + 28.0, top: oy + 4.0, right: ox + 20.0 + row_w, bottom: oy + row_h }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                    self.start_page_rects.push((ox + 20.0, oy, ox + 20.0 + row_w, oy + row_h, act));
                    oy += 29.0;
                }

                // 右栏：最近的文件 & 收藏夹
                if w - dock_w > 560.0 {
                    let rx = dock_w + 350.0;
                    let mut ry = ed_top + 42.0;
                    if let Some(ref fg) = b_fg {
                        let rh = to_wide("最近的文件");
                        rt.DrawText(&rh[..rh.len() - 1], &self.start_title_fmt, &D2D_RECT_F { left: rx, top: ry, right: rx + 260.0, bottom: ry + 28.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                    ry += 38.0;
                    if self.app_state.recent.is_empty() {
                        if let Some(ref gf) = b_gutter_fg {
                            let em = to_wide("（暂无最近打开的文件）");
                            rt.DrawText(&em[..em.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: rx, top: ry, right: w - 40.0, bottom: ry + 22.0 }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                    } else {
                        for p in self.app_state.recent.iter().take(10) {
                            let idx = self.start_page_rects.len();
                            let row_r = (w - 40.0).max(rx + 120.0);
                            if self.hover_start_idx == Some(idx) {
                                if let Some(ref hbr) = hb {
                                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: rx - 6.0, top: ry - 1.0, right: row_r, bottom: ry + 23.0 }, radiusX: 4.0, radiusY: 4.0 }, hbr);
                                }
                            }
                            if let Some(ref br) = lb {
                                let wp = to_wide(p);
                                rt.DrawText(&wp[..wp.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: rx, top: ry + 2.0, right: row_r - 6.0, bottom: ry + 22.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                            self.start_page_rects.push((rx - 6.0, ry - 1.0, row_r, ry + 23.0, StartAction::OpenPath(p.clone())));
                            ry += 26.0;
                        }
                    }
                    if !self.app_state.favorites.is_empty() {
                        ry += 16.0;
                        if let Some(ref fg) = b_fg {
                            let fh = to_wide("收藏夹");
                            rt.DrawText(&fh[..fh.len() - 1], &self.start_title_fmt, &D2D_RECT_F { left: rx, top: ry, right: rx + 260.0, bottom: ry + 28.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                        ry += 34.0;
                        for f in self.app_state.favorites.iter().take(6) {
                            let idx = self.start_page_rects.len();
                            let row_r = (w - 40.0).max(rx + 120.0);
                            if self.hover_start_idx == Some(idx) {
                                if let Some(ref hbr) = hb {
                                    rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: rx - 6.0, top: ry - 1.0, right: row_r, bottom: ry + 23.0 }, radiusX: 4.0, radiusY: 4.0 }, hbr);
                                }
                            }
                            if let Some(ref br) = lb {
                                let wf = to_wide(f);
                                rt.DrawText(&wf[..wf.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: rx, top: ry + 2.0, right: row_r - 6.0, bottom: ry + 22.0 }, br, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                            self.start_page_rects.push((rx - 6.0, ry - 1.0, row_r, ry + 23.0, StartAction::OpenPath(f.clone())));
                            ry += 26.0;
                        }
                    }
                }
            }

            // 1.15 代码缩略图 (MiniMap)
            if mm_w > 0.0 {
                let mm_x = w - SCROLLBAR_W - mm_w;
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: mm_x, top: ed_top, right: mm_x + mm_w, bottom: ed_bottom }, ch);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: mm_x, y: ed_top }, D2D_POINT_2F { x: mm_x, y: ed_bottom }, bd, 1.0, None);
                }
                let lines = &self.tabs[self.active].lines;
                let total_lines = lines.len().max(1);
                let ed_h = (ed_bottom - ed_top).max(1.0);
                let step = (ed_h / total_lines as f32).clamp(1.2, 3.5);
                let max_draw = (ed_h / step).ceil() as usize;
                let line_col = if self.theme.dark {
                    Rgb { r: 0.62, g: 0.66, b: 0.74, a: 0.55 }
                } else {
                    Rgb { r: 0.35, g: 0.39, b: 0.45, a: 0.45 }
                };
                if let Some(ref lb) = mk_brush(line_col) {
                    for (i, ln) in lines.iter().take(max_draw).enumerate() {
                        let t = ln.trim();
                        if t.is_empty() {
                            continue;
                        }
                        let ind = (ln.len() - ln.trim_start().len()).min(24) as f32 * 0.9;
                        let len_w = (t.chars().count() as f32 * 0.85).min(mm_w - 8.0 - ind);
                        let ry = ed_top + i as f32 * step;
                        rt.FillRectangle(&D2D_RECT_F { left: mm_x + 4.0 + ind, top: ry, right: mm_x + 4.0 + ind + len_w.max(2.0), bottom: ry + (step - 0.5).max(1.0) }, lb);
                    }
                }
                let total_h = self.total_content_height().max(ed_h);
                let view_frac = (ed_h / total_h).clamp(0.05, 1.0);
                let top_frac = (self.doc().scroll_y / total_h).clamp(0.0, 1.0 - view_frac);
                let vy0 = ed_top + top_frac * ed_h;
                let vy1 = (vy0 + view_frac * ed_h).min(ed_bottom);
                if let Some(ref vb) = mk_brush(self.theme.sel_bg.with_alpha(0.32)) {
                    rt.FillRectangle(&D2D_RECT_F { left: mm_x + 1.0, top: vy0, right: mm_x + mm_w - 1.0, bottom: vy1 }, vb);
                }
            }

            // 1.3 横向列标尺 (Ruler) — 精致小号字与柔和刻度
            if rl_h > 0.0 {
                let ry = ed_top - rl_h;
                if let Some(ref rb) = mk_brush(self.theme.ruler_bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: dock_w, top: ry, right: w, bottom: ed_top }, rb);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: dock_w, y: ed_top - 0.5 }, D2D_POINT_2F { x: w, y: ed_top - 0.5 }, bd, 1.0, None);
                }
                if let Some(ref rf) = mk_brush(self.theme.ruler_fg) {
                    let cw = (14.5 + self.zoom as f32).max(9.0) * 0.55;
                    let max_cols = (((editor_right - dock_w - GUTTER_W) / cw) as usize).min(240);
                    for col in 0..=max_cols {
                        let rx = dock_w + GUTTER_W + 6.0 + col as f32 * cw - scroll_x;
                        if rx < dock_w + GUTTER_W || rx > editor_right {
                            continue;
                        }
                        if col % 10 == 0 {
                            rt.DrawLine(D2D_POINT_2F { x: rx, y: ed_top - 6.0 }, D2D_POINT_2F { x: rx, y: ed_top }, rf, 1.0, None);
                            let lbl = to_wide(&col.to_string());
                            rt.DrawText(&lbl[..lbl.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: rx + 2.0, top: ry + 2.0, right: rx + 28.0, bottom: ed_top - 4.0 }, rf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        } else if col % 5 == 0 {
                            rt.DrawLine(D2D_POINT_2F { x: rx, y: ed_top - 3.5 }, D2D_POINT_2F { x: rx, y: ed_top }, rf, 1.0, None);
                        }
                    }
                    let cur_rx = dock_w + GUTTER_W + 6.0 + caret.col as f32 * cw - scroll_x;
                    if cur_rx >= dock_w + GUTTER_W && cur_rx <= editor_right {
                        let acc = if self.theme.dark { Rgb::from_hex("#58A6FF").unwrap() } else { Rgb::from_hex("#0078D4").unwrap() };
                        if let Some(ref cb) = mk_brush(acc) {
                            rt.FillRectangle(&D2D_RECT_F { left: cur_rx - 2.0, top: ed_top - 4.0, right: cur_rx + 2.0, bottom: ed_top }, cb);
                        }
                    }
                }
            }

            // 1.2 右侧原生风格垂直滚动条（带上下箭头按钮）
            let sb_track_c = if self.theme.dark { Rgb::from_hex("#23252A").unwrap() } else { Rgb::from_hex("#F1F3F5").unwrap() };
            let sb_thumb_c = if self.theme.dark { Rgb::from_hex("#5A5E66").unwrap() } else { Rgb::from_hex("#C1C6CE").unwrap() };
            if let Some((sb_x, sb_top, thumb_y, thumb_h, _)) = self.vscroll_thumb_rect() {
                if let Some(ref tb) = mk_brush(sb_track_c) {
                    rt.FillRectangle(&D2D_RECT_F { left: sb_x, top: sb_top, right: w, bottom: ed_bottom }, tb);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: sb_x, y: sb_top }, D2D_POINT_2F { x: sb_x, y: ed_bottom }, bd, 1.0, None);
                }
                if let Some(ref gf) = b_gutter_fg {
                    let up = to_wide("▴");
                    let dn = to_wide("▾");
                    rt.DrawText(&up[..up.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: sb_x + 3.5, top: sb_top + 1.0, right: w, bottom: sb_top + SB_BTN_H }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    rt.DrawText(&dn[..dn.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: sb_x + 3.5, top: ed_bottom - SB_BTN_H, right: w, bottom: ed_bottom }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
                if let Some(ref tb) = mk_brush(sb_thumb_c) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: sb_x + 3.0,
                                top: thumb_y + 1.0,
                                right: w - 3.0,
                                bottom: thumb_y + thumb_h - 1.0,
                            },
                            radiusX: 3.0,
                            radiusY: 3.0,
                        },
                        tb,
                    );
                }
            }

            // 1.25 底部水平滚动条（关闭自动换行时显示）
            if let Some((hs_x, hs_y, h_thumb_x, h_thumb_w, _)) = self.hscroll_thumb_rect() {
                let hs_right = w - SCROLLBAR_W - mm_w - pv_w;
                if let Some(ref tb) = mk_brush(sb_track_c) {
                    rt.FillRectangle(&D2D_RECT_F { left: dock_w, top: hs_y, right: w, bottom: hs_y + hs_h }, tb);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: dock_w, y: hs_y + 0.5 }, D2D_POINT_2F { x: w, y: hs_y + 0.5 }, bd, 1.0, None);
                }
                if let Some(ref tb) = mk_brush(sb_thumb_c) {
                    rt.FillRoundedRectangle(
                        &D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: h_thumb_x.max(hs_x + SB_BTN_H),
                                top: hs_y + 3.0,
                                right: (h_thumb_x + h_thumb_w).min(hs_right - SB_BTN_H),
                                bottom: hs_y + hs_h - 3.0,
                            },
                            radiusX: 3.0,
                            radiusY: 3.0,
                        },
                        tb,
                    );
                }
                if let Some(ref gf) = b_gutter_fg {
                    let la = to_wide("‹");
                    let ra = to_wide("›");
                    rt.DrawText(&la[..la.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: hs_x + 4.0, top: hs_y, right: hs_x + SB_BTN_H, bottom: hs_y + hs_h }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    rt.DrawText(&ra[..ra.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: hs_right - SB_BTN_H + 4.0, top: hs_y, right: hs_right, bottom: hs_y + hs_h }, gf, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
            }

            // 1.5 停靠侧栏绘制（7 标签：文件/打开/大纲/书签/片段/收藏/Git）
            if dock_w > 0.0 {
                let d_top = ed_top - rl_h;
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: 0.0, top: d_top, right: dock_w, bottom: ed_bottom },
                        ch,
                    );
                }
                rt.PushAxisAlignedClip(
                    &D2D_RECT_F { left: 0.0, top: d_top, right: dock_w, bottom: ed_bottom },
                    Default::default(),
                );
                let labels = [
                    ("文件", dock::DockTab::Files),
                    ("打开", dock::DockTab::OpenTabs),
                    ("大纲", dock::DockTab::Outline),
                    ("书签", dock::DockTab::Bookmarks),
                    ("片段", dock::DockTab::Snippets),
                    ("收藏", dock::DockTab::Favorites),
                    ("Git", dock::DockTab::Git),
                ];
                let bw = dock_w / 7.0;
                for (i, (lbl, kind)) in labels.iter().enumerate() {
                    let bx = i as f32 * bw;
                    if self.dock_tab == *kind {
                        if let Some(ref ta) = b_tab_active {
                            rt.FillRectangle(&D2D_RECT_F { left: bx, top: d_top, right: bx + bw, bottom: d_top + 26.0 }, ta);
                        }
                    }
                    if let Some(ref fg) = b_fg {
                        let wlbl = to_wide(lbl);
                        rt.DrawText(
                            &wlbl[..wlbl.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F { left: bx + 3.0, top: d_top + 4.0, right: bx + bw - 1.0, bottom: d_top + 24.0 },
                            fg,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                    }
                }
                let list_top = d_top + 28.0;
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
                    dock::DockTab::Favorites => {
                        if self.app_state.favorites.is_empty() {
                            rows_txt.push("  (文件->收藏当前文件)".into());
                        } else {
                            for f in &self.app_state.favorites {
                                let name = Path::new(f).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| f.clone());
                                rows_txt.push(format!("★ {}", name));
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
                    rt.DrawLine(D2D_POINT_2F { x: dock_w, y: d_top }, D2D_POINT_2F { x: dock_w, y: ed_bottom }, bd, 1.0, None);
                }
            }

            // 1.8 底部双模式面板（搜索结果 / 输出窗口）
            if panel_h > 0.0 {
                let p_top = ed_bottom;
                let p_bot = (h - sb_h).max(p_top);
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: p_top, right: w, bottom: p_bot }, ch);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: p_top }, D2D_POINT_2F { x: w, y: p_top }, bd, 1.0, None);
                }
                if self.bottom_tab == dock::BottomTab::Search {
                    if let Some(ref ta) = b_tab_active {
                        rt.FillRectangle(&D2D_RECT_F { left: 6.0, top: p_top + 1.0, right: 120.0, bottom: p_top + 24.0 }, ta);
                    }
                } else if let Some(ref ta) = b_tab_active {
                    rt.FillRectangle(&D2D_RECT_F { left: 124.0, top: p_top + 1.0, right: 210.0, bottom: p_top + 24.0 }, ta);
                }
                if let Some(ref fg) = b_fg {
                    let s_lbl = to_wide(&format!("搜索结果 ({})", self.search_hits.len()));
                    rt.DrawText(&s_lbl[..s_lbl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: 12.0, top: p_top + 4.0, right: 118.0, bottom: p_top + 24.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    let o_lbl = to_wide(&format!("输出 ({})", self.output_logs.len()));
                    rt.DrawText(&o_lbl[..o_lbl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: 132.0, top: p_top + 4.0, right: 208.0, bottom: p_top + 24.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    let c_lbl = to_wide("[关闭 ×]");
                    rt.DrawText(&c_lbl[..c_lbl.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: w - 68.0, top: p_top + 4.0, right: w - 8.0, bottom: p_top + 24.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());

                    let row_h = 20.0f32;
                    let skip = (self.panel_scroll / row_h).floor().max(0.0) as usize;
                    if self.bottom_tab == dock::BottomTab::Search {
                        for (idx, hit) in self.search_hits.iter().skip(skip).enumerate() {
                            let ry = p_top + 26.0 + idx as f32 * row_h;
                            if ry > p_bot {
                                break;
                            }
                            let line_txt = format!("{}:{}: {}", hit.file_name, hit.line + 1, hit.preview);
                            let lw = to_wide(&line_txt);
                            rt.DrawText(&lw[..lw.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: 12.0, top: ry + 1.0, right: w - 12.0, bottom: ry + row_h }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                    } else {
                        for (idx, msg) in self.output_logs.iter().rev().skip(skip).enumerate() {
                            let ry = p_top + 26.0 + idx as f32 * row_h;
                            if ry > p_bot {
                                break;
                            }
                            let lw = to_wide(msg);
                            rt.DrawText(&lw[..lw.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: 12.0, top: ry + 1.0, right: w - 12.0, bottom: ry + row_h }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        }
                    }
                }
            }

            // 1.9 主工具条绘制（纯 Direct2D 多色矢量图标 + 下拉箭头）
            self.toolbar_rects.clear();
            self.toolbar_seps.clear();
            if tb_h > 0.0 {
                let tb_bg = if self.theme.dark { Rgb::from_hex("#252526").unwrap() } else { Rgb::from_hex("#FFFFFF").unwrap() };
                if let Some(ref tbg) = mk_brush(tb_bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: tb_h }, tbg);
                }
                let (rects, seps) = toolbar::layout_toolbar(w);
                if let Some(ref bd) = b_border {
                    for sx in &seps {
                        rt.DrawLine(D2D_POINT_2F { x: *sx, y: 6.0 }, D2D_POINT_2F { x: *sx, y: tb_h - 6.0 }, bd, 1.0, None);
                    }
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: tb_h - 0.5 }, D2D_POINT_2F { x: w, y: tb_h - 0.5 }, bd, 1.0, None);
                }
                let hover_fill = if self.theme.dark { Rgb::from_hex("#354152").unwrap() } else { Rgb::from_hex("#DCEBFF").unwrap() };
                let hover_edge = if self.theme.dark { Rgb::from_hex("#58A6FF").unwrap() } else { Rgb::from_hex("#8AB8F0").unwrap() };
                let active_fill = if self.theme.dark { Rgb::from_hex("#2E3B4E").unwrap() } else { Rgb::from_hex("#E5F0FD").unwrap() };
                let active_edge = if self.theme.dark { Rgb::from_hex("#4B8AD6").unwrap() } else { Rgb::from_hex("#9BC2F1").unwrap() };
                for r in &rects {
                    let hovered = self.hover_tool_id == Some(r.id);
                    let active = (r.id == menu::ID_VIEW_WORD_WRAP && self.word_wrap)
                        || (r.id == menu::ID_VIEW_MINIMAP && self.show_minimap)
                        || (r.id == menu::ID_VIEW_RULER && self.show_ruler)
                        || (r.id == menu::ID_VIEW_SPLIT_V && self.split_mode != SplitMode::None)
                        || (r.id == menu::ID_VIEW_TOGGLE_DARK && self.theme.dark)
                        || (r.id == menu::ID_DOCK_TOGGLE && self.dock_visible)
                        || (r.id == menu::ID_VIEW_STARTPAGE && self.show_start_page)
                        || (r.id == menu::ID_MACRO_RECORD && self.macro_rec.recording);
                    if hovered || active {
                        let (fc, ec) = if r.id == menu::ID_MACRO_RECORD && self.macro_rec.recording {
                            (Rgb { r: 0.90, g: 0.25, b: 0.25, a: 0.22 }, Rgb { r: 0.85, g: 0.22, b: 0.22, a: 0.65 })
                        } else if hovered {
                            (hover_fill, hover_edge)
                        } else {
                            (active_fill, active_edge)
                        };
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F { left: r.x0, top: 3.0, right: r.x1, bottom: tb_h - 3.0 },
                            radiusX: 3.0,
                            radiusY: 3.0,
                        };
                        if let Some(ref fb) = mk_brush(fc) {
                            rt.FillRoundedRectangle(&rr, fb);
                        }
                        if let Some(ref eb) = mk_brush(ec) {
                            rt.DrawRoundedRectangle(&rr, eb, 1.0, None);
                        }
                    }
                    let icx = if r.has_dropdown { r.x0 + 13.0 } else { (r.x0 + r.x1) * 0.5 };
                    icons::draw_icon(&self.d2d, &rt, r.icon, icx, tb_h * 0.5, self.theme.dark, active);
                    if r.has_dropdown {
                        icons::draw_dropdown_caret(&self.d2d, &rt, r.x1 - 5.5, tb_h * 0.5 + 0.5, self.theme.dark);
                    }
                }
                self.toolbar_rects = rects;
                self.toolbar_seps = seps;
            }

            // 1.95 Markdown 专属第二行格式工具栏
            self.md_toolbar_rects.clear();
            if md_tb_h > 0.0 {
                let md_top = tb_h;
                let md_bg = if self.theme.dark { Rgb::from_hex("#2A2B2F").unwrap() } else { Rgb::from_hex("#FAFBFD").unwrap() };
                if let Some(ref mb) = mk_brush(md_bg) {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: md_top, right: w, bottom: md_top + md_tb_h }, mb);
                }
                let (mrects, mseps) = toolbar::layout_md_toolbar(w);
                if let Some(ref bd) = b_border {
                    for sx in &mseps {
                        rt.DrawLine(D2D_POINT_2F { x: *sx, y: md_top + 5.0 }, D2D_POINT_2F { x: *sx, y: md_top + md_tb_h - 5.0 }, bd, 1.0, None);
                    }
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: md_top + md_tb_h - 0.5 }, D2D_POINT_2F { x: w, y: md_top + md_tb_h - 0.5 }, bd, 1.0, None);
                }
                let h_col = if self.theme.dark { Rgb::from_hex("#7AA2F7").unwrap() } else { Rgb::from_hex("#254A8A").unwrap() };
                let hover_fill = if self.theme.dark { Rgb::from_hex("#354152").unwrap() } else { Rgb::from_hex("#DCEBFF").unwrap() };
                let hover_edge = if self.theme.dark { Rgb::from_hex("#58A6FF").unwrap() } else { Rgb::from_hex("#8AB8F0").unwrap() };
                let pill_bg = if self.theme.dark { Rgb::from_hex("#525866").unwrap() } else { Rgb::from_hex("#374151").unwrap() };
                for mr in &mrects {
                    let hovered = self.hover_md_tool_id == Some(mr.id);
                    let active = mr.id == menu::ID_MD_PREVIEW_PANE && self.md_preview_visible;
                    if hovered || active {
                        let rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F { left: mr.x0, top: md_top + 2.0, right: mr.x1, bottom: md_top + md_tb_h - 2.0 },
                            radiusX: 3.0,
                            radiusY: 3.0,
                        };
                        if let Some(ref fb) = mk_brush(hover_fill) {
                            rt.FillRoundedRectangle(&rr, fb);
                        }
                        if let Some(ref eb) = mk_brush(hover_edge) {
                            rt.DrawRoundedRectangle(&rr, eb, 1.0, None);
                        }
                    }
                    let rc = D2D_RECT_F { left: mr.x0, top: md_top + 4.0, right: mr.x1, bottom: md_top + md_tb_h - 2.0 };
                    match mr.glyph {
                        toolbar::MdToolGlyph::Bold => {
                            if let Some(ref fg) = b_fg {
                                let wch = to_wide("B");
                                rt.DrawText(&wch[..wch.len() - 1], &self.md_bold_fmt, &rc, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                        }
                        toolbar::MdToolGlyph::Italic => {
                            if let Some(ref fg) = b_fg {
                                let wch = to_wide("I");
                                rt.DrawText(&wch[..wch.len() - 1], &self.md_italic_fmt, &rc, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                        }
                        toolbar::MdToolGlyph::Underline => {
                            if let Some(ref fg) = b_fg {
                                let wch = to_wide("U");
                                rt.DrawText(&wch[..wch.len() - 1], &self.md_bold_fmt, &rc, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                                let cx = (mr.x0 + mr.x1) * 0.5;
                                rt.DrawLine(D2D_POINT_2F { x: cx - 5.0, y: md_top + 19.5 }, D2D_POINT_2F { x: cx + 5.0, y: md_top + 19.5 }, fg, 1.1, None);
                            }
                        }
                        toolbar::MdToolGlyph::H(lv) => {
                            if let Some(ref hc) = mk_brush(h_col) {
                                let s = format!("H{}", lv);
                                let wch = to_wide(&s);
                                rt.DrawText(&wch[..wch.len() - 1], &self.md_badge_fmt, &D2D_RECT_F { top: md_top + 5.5, ..rc }, hc, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                        }
                        toolbar::MdToolGlyph::Toc => {
                            if let Some(ref pb) = mk_brush(pill_bg) {
                                rt.FillRoundedRectangle(&D2D1_ROUNDED_RECT { rect: D2D_RECT_F { left: mr.x0 + 2.0, top: md_top + 5.0, right: mr.x1 - 2.0, bottom: md_top + md_tb_h - 5.0 }, radiusX: 3.0, radiusY: 3.0 }, pb);
                            }
                            if let Some(ref wb) = mk_brush(Rgb::from_hex("#FFFFFF").unwrap()) {
                                let wch = to_wide("TOC");
                                rt.DrawText(&wch[..wch.len() - 1], &self.ruler_fmt, &D2D_RECT_F { left: mr.x0 + 5.0, top: md_top + 6.5, right: mr.x1 - 2.0, bottom: md_top + md_tb_h - 4.0 }, wb, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                            }
                        }
                        toolbar::MdToolGlyph::Icon(ic) => {
                            icons::draw_icon(&self.d2d, &rt, ic, (mr.x0 + mr.x1) * 0.5, md_top + md_tb_h * 0.5, self.theme.dark, active);
                        }
                    }
                }
                self.md_toolbar_rects = mrects;
            }

            // 2. 顶部标签栏（多文件或手动关闭自动隐藏时显示）
            self.tab_rects.clear();
            let tab_top = tb_h + md_tb_h;
            if tab_h > 0.0 {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: 0.0, top: tab_top, right: w, bottom: tab_top + tab_h },
                        ch,
                    );
                }
                let accent = if self.theme.dark { Rgb::from_hex("#3794FF").unwrap() } else { Rgb::from_hex("#0078D4").unwrap() };
                let muted_fg = if self.theme.dark { Rgb::from_hex("#9DA5B4").unwrap() } else { Rgb::from_hex("#555D6B").unwrap() };
                let mut tx = 4.0f32;
                for (idx, t) in self.tabs.iter().enumerate() {
                    let is_active = idx == self.active;
                    let title_w16: Vec<u16> = t.title.encode_utf16().collect();
                    let mut text_w = t.title.chars().count() as f32 * 8.0;
                    if let Ok(tl) = self.dwrite.CreateTextLayout(&title_w16, &self.ui_fmt, 400.0, tab_h) {
                        let mut tm = Default::default();
                        if tl.GetMetrics(&mut tm).is_ok() {
                            text_w = tm.widthIncludingTrailingWhitespace;
                        }
                    }
                    let dot_pad = if t.dirty { 12.0 } else { 0.0 };
                    let tw = (text_w + 38.0 + dot_pad).clamp(84.0, 210.0);
                    if is_active {
                        if let Some(ref ta) = b_tab_active {
                            rt.FillRectangle(
                                &D2D_RECT_F { left: tx, top: tab_top + 2.0, right: tx + tw, bottom: tab_top + tab_h + 1.0 },
                                ta,
                            );
                        }
                        if let Some(ref ab) = mk_brush(accent) {
                            rt.FillRectangle(
                                &D2D_RECT_F { left: tx, top: tab_top + 1.0, right: tx + tw, bottom: tab_top + 3.0 },
                                ab,
                            );
                        }
                    }
                    if t.dirty {
                        if let Some(ref db) = mk_brush(accent) {
                            rt.FillEllipse(&D2D1_ELLIPSE { point: D2D_POINT_2F { x: tx + 11.0, y: tab_top + tab_h * 0.5 + 0.5 }, radiusX: 2.8, radiusY: 2.8 }, db);
                        }
                    }
                    let label_brush = if is_active { b_fg.clone() } else { mk_brush(muted_fg) };
                    if let Some(ref fg) = label_brush {
                        let lw = to_wide(&t.title);
                        rt.DrawText(
                            &lw[..lw.len() - 1],
                            &self.ui_fmt,
                            &D2D_RECT_F { left: tx + 10.0 + dot_pad, top: tab_top + 6.0, right: tx + tw - 22.0, bottom: tab_top + tab_h - 2.0 },
                            fg,
                            D2D1_DRAW_TEXT_OPTIONS_CLIP,
                            Default::default(),
                        );
                        let xcx = tx + tw - 12.0;
                        let xcy = tab_top + tab_h * 0.5 + 0.5;
                        rt.DrawLine(D2D_POINT_2F { x: xcx - 3.2, y: xcy - 3.2 }, D2D_POINT_2F { x: xcx + 3.2, y: xcy + 3.2 }, fg, 1.1, None);
                        rt.DrawLine(D2D_POINT_2F { x: xcx + 3.2, y: xcy - 3.2 }, D2D_POINT_2F { x: xcx - 3.2, y: xcy + 3.2 }, fg, 1.1, None);
                    }
                    if let Some(ref bd) = b_border {
                        rt.DrawLine(D2D_POINT_2F { x: tx + tw, y: tab_top + 5.0 }, D2D_POINT_2F { x: tx + tw, y: tab_top + tab_h - 4.0 }, bd, 1.0, None);
                    }
                    self.tab_rects.push((tx, tx + tw, idx));
                    tx += tw + 2.0;
                }
                self.plus_rect = (tx + 2.0, tx + 28.0);
                if let Some(ref fg) = mk_brush(muted_fg) {
                    let pcx = tx + 14.0;
                    let pcy = tab_top + tab_h * 0.5 + 0.5;
                    rt.DrawLine(D2D_POINT_2F { x: pcx - 4.5, y: pcy }, D2D_POINT_2F { x: pcx + 4.5, y: pcy }, fg, 1.25, None);
                    rt.DrawLine(D2D_POINT_2F { x: pcx, y: pcy - 4.5 }, D2D_POINT_2F { x: pcx, y: pcy + 4.5 }, fg, 1.25, None);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: tab_top + tab_h - 0.5 }, D2D_POINT_2F { x: w, y: tab_top + tab_h - 0.5 }, bd, 1.0, None);
                }
            }

            // 查找栏底色
            if self.find.visible {
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(
                        &D2D_RECT_F { left: 0.0, top: tb_h + md_tb_h + tab_h, right: w, bottom: tb_h + md_tb_h + tab_h + FIND_BAR_H },
                        ch,
                    );
                }
            }

            // 2.5 代码自动补全悬浮弹窗
            if self.ac_visible && !self.ac_items.is_empty() && !self.show_start_page {
                let (cx, csy) = self.caret_xy(caret.line, caret.col);
                let cy = self.visual_y_of_line(caret.line) + csy;
                let px = (dock_w + GUTTER_W + 6.0 + cx - scroll_x).clamp(dock_w + GUTTER_W, (w - 210.0).max(dock_w + GUTTER_W));
                let py = (ed_top + cy - scroll_y + self.line_h + 2.0).min((ed_bottom - 180.0).max(ed_top));
                let pw = 200.0f32;
                let rh = 20.0f32;
                let ph = (self.ac_items.len() as f32 * rh + 4.0).min(180.0);
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: px, top: py, right: px + pw, bottom: py + ph }, ch);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawRectangle(&D2D_RECT_F { left: px, top: py, right: px + pw, bottom: py + ph }, bd, 1.0, None);
                }
                for (idx, it) in self.ac_items.iter().take(8).enumerate() {
                    let ry = py + 2.0 + idx as f32 * rh;
                    if idx == self.ac_selected {
                        if let Some(ref sb) = b_sel {
                            rt.FillRectangle(&D2D_RECT_F { left: px + 1.0, top: ry, right: px + pw - 1.0, bottom: ry + rh }, sb);
                        }
                    }
                    if let Some(ref fg) = b_fg {
                        let wi = to_wide(it);
                        rt.DrawText(&wi[..wi.len() - 1], &self.code_fmt, &D2D_RECT_F { left: px + 8.0, top: ry + 1.0, right: px + pw - 6.0, bottom: ry + rh }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                    }
                }
            }

            // 3. 底部交互式分区状态栏
            self.status_hits.clear();
            if sb_h > 0.0 {
                let st_top = (h - sb_h).max(0.0);
                if let Some(ref ch) = b_chrome {
                    rt.FillRectangle(&D2D_RECT_F { left: 0.0, top: st_top, right: w, bottom: h }, ch);
                }
                if let Some(ref bd) = b_border {
                    rt.DrawLine(D2D_POINT_2F { x: 0.0, y: st_top }, D2D_POINT_2F { x: w, y: st_top }, bd, 1.0, None);
                }
                if let Some(ref fg) = b_fg {
                    let (segs, left_txt) = {
                        let d = self.doc();
                        let syn = d.syntax_name.strip_suffix(".mac").unwrap_or(&d.syntax_name);
                        let th = menu::theme_display_name(&self.theme.name);
                        let segs: [(String, usize, f32); 6] = [
                            (if d.overwrite_mode { "OVR".into() } else { "INS".into() }, menu::ID_EDIT_OVERWRITE, 44.0),
                            (d.eol.clone(), menu::ID_EOL_LF, 48.0),
                            (text::label(&d.encoding).into(), menu::ID_FILE_RELOAD_UTF8, 76.0),
                            (format!("语法: {}", syn), menu::ID_FIND_GOTO_ANYTHING, 108.0),
                            (th, menu::ID_VIEW_TOGGLE_DARK, 84.0),
                            (format!("{}px", (14 + self.zoom).max(9)), menu::ID_VIEW_ZOOM_RESET, 46.0),
                        ];
                        let left_txt = if !self.hover_tool_tip.is_empty() {
                            self.hover_tool_tip.clone()
                        } else {
                            let tip = d
                                .word_at(d.caret)
                                .and_then(|(_, _, w)| {
                                    let k = snippets::snippet_key_for_syntax(&d.syntax_name);
                                    self.calltips.get(k).and_then(|m| m.get(&w.to_lowercase()))
                                })
                                .map(|sig| format!("   |   {}", sig))
                                .unwrap_or_default();
                            let sel_info = match d.selection_stats() {
                                Some((chars, lines)) if lines > 1 => format!("（已选 {} 字符, {} 行）", chars, lines),
                                Some((chars, _)) => format!("（已选 {} 字符）", chars),
                                None => String::new(),
                            };
                            let rec_badge = if self.macro_rec.recording { "  [● 录制宏]" } else { "" };
                            let cf_badge = if conflict_count > 0 { format!("  [⚠ {} 处冲突]", conflict_count) } else { String::new() };
                            format!("行 {}, 列 {}{}{}{}{}", d.caret.line + 1, d.caret.col + 1, sel_info, rec_badge, cf_badge, tip)
                        };
                        (segs, left_txt)
                    };
                    let mut rx = w - 6.0;
                    for (txt, cmd, sw) in segs.iter().rev() {
                        let x0 = (rx - sw).max(200.0);
                        let wt = to_wide(txt);
                        rt.DrawText(&wt[..wt.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: x0 + 4.0, top: st_top + 4.0, right: rx - 2.0, bottom: h - 2.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                        if let Some(ref bd) = b_border {
                            rt.DrawLine(D2D_POINT_2F { x: x0, y: st_top + 4.0 }, D2D_POINT_2F { x: x0, y: h - 4.0 }, bd, 1.0, None);
                        }
                        self.status_hits.push((x0, rx, *cmd));
                        rx = x0;
                    }
                    let sw = to_wide(&left_txt);
                    rt.DrawText(&sw[..sw.len() - 1], &self.ui_fmt, &D2D_RECT_F { left: 10.0, top: st_top + 4.0, right: (rx - 8.0).max(60.0), bottom: h - 2.0 }, fg, D2D1_DRAW_TEXT_OPTIONS_CLIP, Default::default());
                }
            }

            if rt.EndDraw(None, None).is_err() {
                self.rt = None;
            }
        }
    }

    fn handle_command(&mut self, id: usize) {
        if !self.replaying_macro {
            self.macro_rec.record_cmd(id);
        }
        let now = now_ms();
        match id {
            menu::ID_FILE_NEW => {
                self.show_start_page = false;
                let n = self.tabs.len() + 1;
                let mut d = Document::new_empty(&format!("未命名 {}", n));
                d.apply_syntax("txt.mac", &self.bundle);
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                self.update_title();
                self.redraw();
            }
            menu::ID_FILE_TPL_HTML
            | menu::ID_FILE_TPL_CPP
            | menu::ID_FILE_TPL_JAVA
            | menu::ID_FILE_TPL_PHP
            | menu::ID_FILE_TPL_MD
            | menu::ID_FILE_TPL_JSON => {
                let kind = match id {
                    menu::ID_FILE_TPL_HTML => "html",
                    menu::ID_FILE_TPL_CPP => "cpp",
                    menu::ID_FILE_TPL_JAVA => "java",
                    menu::ID_FILE_TPL_PHP => "php",
                    menu::ID_FILE_TPL_MD => "markdown",
                    _ => "json",
                };
                let (title, syn, body) = session::template_content(kind);
                let mut d = Document::from_text(title, None, body, "utf-8", "CRLF", &self.bundle);
                d.apply_syntax(syn, &self.bundle);
                self.show_start_page = false;
                self.tabs.push(d);
                self.active = self.tabs.len() - 1;
                self.update_title();
                self.redraw();
            }
            menu::ID_SESSION_SAVE => self.save_session_now(),
            menu::ID_SESSION_RESTORE => self.restore_session_now(),
            menu::ID_FAV_TOGGLE => {
                let target = self
                    .doc()
                    .path
                    .clone()
                    .or_else(|| self.workspace_dir.as_ref().map(|p| p.to_string_lossy().into_owned()));
                if let Some(p) = target {
                    let added = self.app_state.toggle_favorite(&p);
                    self.log_output(&format!("{}收藏：{}", if added { "已加入" } else { "已取消" }, p));
                    self.redraw();
                } else {
                    rfd::MessageDialog::new().set_title("收藏夹").set_description("请先保存当前文件或打开工作区文件夹。").show();
                }
            }
            menu::ID_EDIT_OVERWRITE => {
                let ovr = {
                    let d = self.doc_mut();
                    d.overwrite_mode = !d.overwrite_mode;
                    d.overwrite_mode
                };
                self.log_output(if ovr { "已切换为覆写模式 (OVR)" } else { "已切换为插入模式 (INS)" });
                self.redraw();
            }
            menu::ID_MARKER_COLOR_CLEAR => {
                self.doc_mut().clear_user_markers();
                self.redraw();
            }
            x if (menu::ID_MARKER_COLOR_BASE..menu::ID_MARKER_COLOR_BASE + 8).contains(&x) => {
                let cidx = x - menu::ID_MARKER_COLOR_BASE;
                let word = if self.doc().has_selection() {
                    self.doc().selected_text()
                } else {
                    self.doc().word_at(self.doc().caret).map(|(_, _, w)| w).unwrap_or_default()
                };
                if !word.trim().is_empty() && !word.contains('\n') {
                    self.doc_mut().set_user_marker(&word, cidx);
                    self.redraw();
                }
            }
            menu::ID_SEL_AUTOCOMPLETE => self.trigger_autocomplete(),
            menu::ID_VIEW_TOOLBAR => {
                self.show_toolbar = !self.show_toolbar;
                self.app_state.show_toolbar = self.show_toolbar;
                self.app_state.save();
                self.layout_find_bar();
                self.redraw();
            }
            menu::ID_VIEW_TABBAR => {
                self.show_tabbar = !self.show_tabbar;
                self.app_state.show_tabbar = self.show_tabbar;
                self.app_state.save();
                self.layout_find_bar();
                self.redraw();
            }
            menu::ID_VIEW_STATUSBAR => {
                self.show_statusbar = !self.show_statusbar;
                self.app_state.show_statusbar = self.show_statusbar;
                self.app_state.save();
                self.redraw();
            }
            menu::ID_VIEW_RULER => {
                self.show_ruler = !self.show_ruler;
                self.app_state.show_ruler = self.show_ruler;
                self.app_state.save();
                self.redraw();
            }
            menu::ID_VIEW_MINIMAP => {
                self.show_minimap = !self.show_minimap;
                self.app_state.show_minimap = self.show_minimap;
                self.app_state.save();
                self.redraw();
            }
            menu::ID_VIEW_HIDE_SINGLE_TAB => {
                self.hide_single_tab = !self.hide_single_tab;
                self.app_state.hide_single_tab = self.hide_single_tab;
                self.app_state.save();
                self.layout_find_bar();
                self.redraw();
            }
            menu::ID_FILE_PRINT => self.open_print_preview(),
            menu::ID_TOOLS_SETTINGS => self.open_settings_dialog(),
            menu::ID_VIEW_STARTPAGE => {
                self.show_start_page = !self.show_start_page;
                self.redraw();
            }
            menu::ID_VIEW_SPLIT_NONE => {
                self.split_mode = SplitMode::None;
                self.active_pane = 0;
                self.redraw();
            }
            menu::ID_VIEW_SPLIT_H => {
                self.split_mode = if self.split_mode == SplitMode::Horizontal { SplitMode::None } else { SplitMode::Horizontal };
                self.redraw();
            }
            menu::ID_VIEW_SPLIT_V => {
                self.split_mode = if self.split_mode == SplitMode::Vertical { SplitMode::None } else { SplitMode::Vertical };
                self.redraw();
            }
            menu::ID_VIEW_READING_MODE => {
                self.doc_mut().reading_mode = !self.doc().reading_mode;
                self.redraw();
            }
            menu::ID_DOCK_FAVORITES => {
                self.dock_visible = true;
                self.dock_tab = dock::DockTab::Favorites;
                self.dock_scroll = 0.0;
                self.redraw();
            }
            menu::ID_PANEL_OUTPUT => {
                self.panel_visible = true;
                self.bottom_tab = dock::BottomTab::Output;
                self.panel_scroll = 0.0;
                self.redraw();
            }
            menu::ID_DOC_AUTOPAIR => {
                self.auto_pair = !self.auto_pair;
                self.app_state.auto_pair = self.auto_pair;
                self.app_state.save();
                self.log_output(if self.auto_pair { "已开启自动配对括号/引号" } else { "已关闭自动配对括号/引号" });
            }
            menu::ID_DOC_WEB_PREVIEW => self.open_web_preview(),
            menu::ID_MACRO_RECORD => {
                let rec = self.macro_rec.toggle_record();
                self.log_output(if rec { "开始录制宏..." } else { "已停止录制宏。" });
                self.redraw();
            }
            menu::ID_MACRO_PLAY => self.replay_macro_times(1),
            menu::ID_MACRO_REPEAT => self.show_macro_repeat_bar(),
            menu::ID_WIN_SORT_TABS => {
                let cur_title = self.doc().title.clone();
                self.tabs.sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
                if let Some(idx) = self.tabs.iter().position(|t| t.title == cur_title) {
                    self.active = idx;
                }
                self.redraw();
            }
            x if (menu::ID_RECENT_BASE..menu::ID_RECENT_BASE + 16).contains(&x) => {
                let idx = x - menu::ID_RECENT_BASE;
                if let Some(p) = self.app_state.recent.get(idx).cloned() {
                    self.open_path(&p);
                }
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
            menu::ID_FIND_OPEN => self.ensure_find_dlg(false),
            menu::ID_FIND_REPLACE => self.ensure_find_dlg(true),
            menu::ID_FIND_ALL => {
                if self.find_dlg.is_some() {
                    self.run_find_dlg_all();
                } else {
                    self.ensure_find_dlg(false);
                    self.run_find_dlg_all();
                }
            }
            menu::ID_FIND_NEXT_WORD => {
                let word = self.doc().word_at(self.doc().caret).map(|(_, _, w)| w).unwrap_or_default();
                if !word.is_empty() {
                    self.search_opts.query = word.clone();
                    let (fl, fc) = (self.doc().caret.line, self.doc().caret.col + 1);
                    if let Ok(Some((l, sc, ec))) = search::find_next_pos(&self.doc().lines, fl, fc, false, &self.search_opts) {
                        self.record_cursor_history();
                        let d = self.doc_mut();
                        d.anchor = Pos { line: l, col: sc };
                        d.caret = Pos { line: l, col: ec };
                        self.ensure_caret_visible();
                        self.redraw();
                    }
                }
            }
            menu::ID_FIND_PREV_WORD => {
                let word = self.doc().word_at(self.doc().caret).map(|(_, _, w)| w).unwrap_or_default();
                if !word.is_empty() {
                    self.search_opts.query = word.clone();
                    let (fl, fc) = (self.doc().caret.line, self.doc().caret.col);
                    if let Ok(Some((l, sc, ec))) = search::find_next_pos(&self.doc().lines, fl, fc, true, &self.search_opts) {
                        self.record_cursor_history();
                        let d = self.doc_mut();
                        d.anchor = Pos { line: l, col: sc };
                        d.caret = Pos { line: l, col: ec };
                        self.ensure_caret_visible();
                        self.redraw();
                    }
                }
            }
            menu::ID_NAV_BACK => {
                if self.cursor_hist_idx > 0 && !self.cursor_history.is_empty() {
                    self.cursor_hist_idx -= 1;
                    let (ti, pos) = self.cursor_history[self.cursor_hist_idx];
                    if ti < self.tabs.len() {
                        self.active = ti;
                        self.doc_mut().move_caret(pos, false);
                        self.ensure_caret_visible();
                        self.update_title();
                        self.redraw();
                    }
                }
            }
            menu::ID_NAV_FORWARD => {
                if self.cursor_hist_idx + 1 < self.cursor_history.len() {
                    self.cursor_hist_idx += 1;
                    let (ti, pos) = self.cursor_history[self.cursor_hist_idx];
                    if ti < self.tabs.len() {
                        self.active = ti;
                        self.doc_mut().move_caret(pos, false);
                        self.ensure_caret_visible();
                        self.update_title();
                        self.redraw();
                    }
                }
            }
            menu::ID_NAV_LAST_EDIT => {
                if let Some((ti, pos)) = self.last_edit_pos {
                    if ti < self.tabs.len() {
                        self.active = ti;
                        self.doc_mut().move_caret(pos, false);
                        self.ensure_caret_visible();
                        self.update_title();
                        self.redraw();
                    }
                }
            }
            menu::ID_FIND_IN_FILES => {
                let sel = self.doc().selected_text();
                let pre = if !sel.is_empty() && !sel.contains('\n') { sel } else { self.search_opts.query.clone() };
                let dir = self.git_base_dir().to_string_lossy().into_owned();
                if let Some(act) = dialogs::show_find_in_files_dialog(self.hwnd, self.dpi, &pre, &dir) {
                    match act {
                        dialogs::FilesDialogAction::Search(fopts, sopts) => {
                            match search::search_in_files(&fopts, &sopts) {
                                Ok(hits) => {
                                    self.search_hits = hits;
                                    self.panel_visible = true;
                                    self.bottom_tab = dock::BottomTab::Search;
                                    self.panel_scroll = 0.0;
                                    self.log_output(&format!("文件中查找 “{}”：找到 {} 处结果。", sopts.query, self.search_hits.len()));
                                    self.redraw();
                                }
                                Err(e) => { self.log_output(&e); }
                            }
                        }
                        dialogs::FilesDialogAction::Replace(fopts, sopts) => {
                            match search::replace_in_files(&fopts, &sopts) {
                                Ok((mf, rc)) => {
                                    self.log_output(&format!("文件中批量替换完成：修改 {} 个文件，共替换 {} 处。", mf, rc));
                                    rfd::MessageDialog::new()
                                        .set_title("批量替换完成")
                                        .set_description(&format!("已修改 {} 个文件，共替换 {} 处。", mf, rc))
                                        .show();
                                }
                                Err(e) => {
                                    rfd::MessageDialog::new().set_title("批量替换失败").set_description(&e).show();
                                }
                            }
                        }
                    }
                }
            }
            menu::ID_FIND_GOTO_ANYTHING => self.show_goto_anything_bar(),
            menu::ID_FIND_GOTO_LINE => {
                let cur_l = self.doc().caret.line + 1;
                let total_l = self.doc().lines.len();
                if let Some(target) = dialogs::show_jump_dialog(self.hwnd, self.dpi, cur_l, total_l) {
                    self.record_cursor_history();
                    let pos = match target {
                        dialogs::JumpTarget::LineCol(ln, col) => {
                            let l = ln.saturating_sub(1).min(total_l.saturating_sub(1));
                            let c = col.saturating_sub(1).min(self.doc().lines[l].chars().count());
                            Pos { line: l, col: c }
                        }
                        dialogs::JumpTarget::ByteOffset { offset, origin } => {
                            let total_b = self.doc().full_text().len() as isize;
                            let base = match origin {
                                1 => self.doc().pos_to_offset(self.doc().caret) as isize,
                                2 => total_b,
                                _ => 0,
                            };
                            let dst = (base + offset).clamp(0, total_b) as usize;
                            self.doc().offset_to_pos(dst)
                        }
                    };
                    self.doc_mut().move_caret(pos, false);
                    self.ensure_caret_visible();
                    self.redraw();
                }
            }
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
            menu::ID_TOOL_SORT_ADV => {
                let has_sel = self.doc().has_selection();
                if let Some(opts) = dialogs::show_sort_dialog(self.hwnd, self.dpi, has_sel) {
                    let src = if opts.selection_only && has_sel {
                        let (s, e) = self.doc().selection_range();
                        self.doc().lines[s.line..=e.line].to_vec()
                    } else {
                        self.doc().lines.clone()
                    };
                    let sorted = tools::advanced_sort_lines(&src, &opts);
                    let text = sorted.join("\n");
                    if opts.to_new_doc {
                        let d = Document::from_text("排序结果.txt", None, &text, "utf-8", "CRLF", &self.bundle);
                        self.tabs.push(d);
                        self.active = self.tabs.len() - 1;
                    } else if opts.selection_only && has_sel {
                        let (s, e) = self.doc().selection_range();
                        let end_c = self.doc().lines[e.line].chars().count();
                        let d = self.doc_mut();
                        d.anchor = Pos { line: s.line, col: 0 };
                        d.caret = Pos { line: e.line, col: end_c };
                        d.insert_str(&text, now, true);
                    } else {
                        self.doc_mut().select_all();
                        self.doc_mut().insert_str(&text, now, true);
                    }
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_TOOL_COLOR_PICKER => {
                if let Some(hex) = dialogs::show_color_picker_dialog(self.hwnd, self.dpi) {
                    self.doc_mut().insert_str(&hex, now, true);
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_DOC_BATCH_CONVERT => {
                let def_dir = self.git_base_dir().to_string_lossy().into_owned();
                if let Some(opts) = dialogs::show_batch_convert_dialog(self.hwnd, self.dpi, &def_dir) {
                    match tools::batch_convert_files(&opts) {
                        Ok((sc, cv)) => {
                            rfd::MessageDialog::new()
                                .set_title("批量转码完成")
                                .set_description(&format!("已扫描 {} 个文件，转换写入 {} 个文件。", sc, cv))
                                .show();
                        }
                        Err(e) => {
                            rfd::MessageDialog::new().set_title("批量转码失败").set_description(&e).show();
                        }
                    }
                }
            }
            menu::ID_SEL_LINE => {
                self.doc_mut().select_current_line();
                self.redraw();
            }
            menu::ID_EDIT_DEL_WORD => {
                self.doc_mut().delete_word_at_caret(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_WORD_LEFT => {
                self.doc_mut().delete_word_left(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DEL_WORD_RIGHT => {
                self.doc_mut().delete_word_right(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_DUP_SEL => {
                self.doc_mut().duplicate_selection_or_line(now);
                self.update_title();
                self.redraw();
            }
            menu::ID_EDIT_COPY_BOOKMARKS => {
                let s = self.doc_mut().copy_or_cut_bookmarked_lines(false, now);
                if !s.is_empty() {
                    clipboard::set_text(self.hwnd, &s);
                }
            }
            menu::ID_EDIT_CUT_BOOKMARKS => {
                let s = self.doc_mut().copy_or_cut_bookmarked_lines(true, now);
                if !s.is_empty() {
                    clipboard::set_text(self.hwnd, &s);
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_EDIT_PASTE_INDENTED => {
                if let Some(txt) = clipboard::get_text(self.hwnd) {
                    self.doc_mut().paste_indented(&txt, now);
                    self.update_title();
                    self.redraw();
                }
            }
            menu::ID_TOOL_SEQ_NUM => {
                if let Some(opts) = dialogs::show_sequence_dialog(self.hwnd, self.dpi) {
                    let seq = tools::generate_sequence(&opts);
                    if opts.column_insert {
                        let start_l = self.doc().caret.line;
                        let col = self.doc().caret.col;
                        let mut lines = self.doc().lines.clone();
                        for (i, item) in seq.iter().enumerate() {
                            let li = start_l + i;
                            if li >= lines.len() {
                                lines.push(item.clone());
                            } else {
                                let c_idx = col.min(lines[li].chars().count());
                                let b_idx: usize = lines[li].chars().take(c_idx).map(|c| c.len_utf8()).sum();
                                lines[li].insert_str(b_idx, item);
                            }
                        }
                        let txt = lines.join("\n");
                        self.doc_mut().select_all();
                        self.doc_mut().insert_str(&txt, now, true);
                    } else {
                        self.doc_mut().insert_str(&seq.join("\n"), now, true);
                    }
                    self.update_title();
                    self.redraw();
                }
            }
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
            menu::ID_MD_HEADING_1
            | menu::ID_MD_HEADING_2
            | menu::ID_MD_HEADING_3
            | menu::ID_MD_HEADING_4
            | menu::ID_MD_HEADING_5
            | menu::ID_MD_HEADING_6 => {
                let lv = match id {
                    menu::ID_MD_HEADING_1 => 1,
                    menu::ID_MD_HEADING_2 => 2,
                    menu::ID_MD_HEADING_3 => 3,
                    menu::ID_MD_HEADING_4 => 4,
                    menu::ID_MD_HEADING_5 => 5,
                    _ => 6,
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
            menu::ID_MD_BOLD => self.md_wrap_selection("**", "**", "粗体文本"),
            menu::ID_MD_ITALIC => self.md_wrap_selection("*", "*", "斜体文本"),
            menu::ID_MD_UNDERLINE => self.md_wrap_selection("<u>", "</u>", "下划线文本"),
            menu::ID_MD_LINK => self.md_wrap_selection("[", "](https://example.com)", "链接文字"),
            menu::ID_MD_IMAGE => self.md_wrap_selection("![", "](image.png)", "图片说明"),
            menu::ID_MD_HR => {
                self.doc_mut().insert_str("\n---\n", now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_CODE => {
                let sel = self.doc().selected_text();
                if sel.contains('\n') {
                    let rep = format!("```\n{}\n```", sel);
                    self.doc_mut().insert_str(&rep, now, true);
                } else {
                    let body = if sel.is_empty() { "code" } else { &sel };
                    let rep = format!("`{}`", body);
                    self.doc_mut().insert_str(&rep, now, true);
                }
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_UL => {
                let (s, e) = self.doc().selection_range();
                let (l0, l1) = (s.line, e.line);
                let block = self.doc().lines[l0..=l1].join("\n");
                let updated = tools::markdown_toggle_prefix_lines(&block, "- ");
                let end_col = self.doc().lines[l1].chars().count();
                let d = self.doc_mut();
                d.anchor = Pos { line: l0, col: 0 };
                d.caret = Pos { line: l1, col: end_col };
                d.insert_str(&updated, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_OL => {
                let (s, e) = self.doc().selection_range();
                let (l0, l1) = (s.line, e.line);
                let block = self.doc().lines[l0..=l1].join("\n");
                let updated = tools::markdown_toggle_ordered_lines(&block);
                let end_col = self.doc().lines[l1].chars().count();
                let d = self.doc_mut();
                d.anchor = Pos { line: l0, col: 0 };
                d.caret = Pos { line: l1, col: end_col };
                d.insert_str(&updated, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_TASK_DONE => {
                let (s, e) = self.doc().selection_range();
                let lines = tools::markdown_toggle_task_done_lines(&self.doc().lines, s.line, e.line);
                let text = lines.join("\n");
                self.doc_mut().select_all();
                self.doc_mut().insert_str(&text, now, true);
                self.doc_mut().move_caret(s, false);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_QUOTE => {
                let (s, e) = self.doc().selection_range();
                let (l0, l1) = (s.line, e.line);
                let block = self.doc().lines[l0..=l1].join("\n");
                let updated = tools::markdown_toggle_prefix_lines(&block, "> ");
                let end_col = self.doc().lines[l1].chars().count();
                let d = self.doc_mut();
                d.anchor = Pos { line: l0, col: 0 };
                d.caret = Pos { line: l1, col: end_col };
                d.insert_str(&updated, now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_TOC => {
                let toc = tools::markdown_generate_toc(&self.doc().lines);
                self.doc_mut().insert_str(&format!("{}\n\n", toc), now, true);
                self.update_title();
                self.redraw();
            }
            menu::ID_MD_PREVIEW_PANE => {
                self.md_preview_visible = !self.md_preview_visible;
                self.md_preview_scroll = 0.0;
                self.redraw();
            }
            menu::ID_MD_EXPORT_HTML => self.export_markdown_html(),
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
                        "MiniEdit 2.3.0（原生 Win32 + DirectWrite 版）\n\n\
                         轻量级独立桌面代码编辑器，直接解释 syntax/*.mac 与 theme/*.ini 规则文件。\n\
                         支持原生多色矢量图标主工具条、Markdown 专属格式工具栏与内置分屏实时预览、标题/代码折叠、双滚动条、设置弹窗、Git 面板与冲突解决、宏录制、8 色标记、列块编辑与 HTML/打印导出。",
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

        if !self.replaying_macro {
            self.macro_rec.record_key(vk, ctrl, shift, alt);
        }

        if self.ac_visible {
            match vk {
                0x26 => { // Up
                    self.ac_selected = self.ac_selected.saturating_sub(1);
                    self.redraw();
                    return true;
                }
                0x28 => { // Down
                    if self.ac_selected + 1 < self.ac_items.len().min(8) {
                        self.ac_selected += 1;
                    }
                    self.redraw();
                    return true;
                }
                0x0D | 0x09 => { // Enter / Tab
                    self.accept_autocomplete();
                    return true;
                }
                0x1B => { // Esc
                    self.ac_visible = false;
                    self.redraw();
                    return true;
                }
                _ => {}
            }
        }

        if vk == 0x2D && !ctrl && !alt { // Insert
            self.handle_command(menu::ID_EDIT_OVERWRITE);
            return true;
        }

        if ctrl && !alt {
            if vk == 0x20 { // Ctrl+Space
                self.trigger_autocomplete();
                return true;
            }
            if vk <= 0xFF {
                match vk as u8 {
                    b'R' if shift => { self.handle_command(menu::ID_MACRO_RECORD); return true; }
                    b'P' if shift => { self.handle_command(menu::ID_MACRO_PLAY); return true; }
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
                    0x72 if shift => { self.handle_command(menu::ID_FIND_PREV_WORD); return true; } // Ctrl+Shift+F3
                    0x72 => { self.handle_command(menu::ID_FIND_NEXT_WORD); return true; } // Ctrl+F3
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
                0x25 => { self.handle_command(menu::ID_NAV_BACK); return true; } // Alt+Left
                0x27 => { self.handle_command(menu::ID_NAV_FORWARD); return true; } // Alt+Right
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
                    let sb_h = app.statusbar_height();
                    let (_, _, win_w, win_h) = app.client_dip();
                    let ed_bottom = (win_h - sb_h - app.panel_height() - app.hscroll_height()).max(ed_top);
                    let ed_right = (win_w - SCROLLBAR_W - app.minimap_width() - app.md_preview_width()).max(app.dock_width() + GUTTER_W);
                    if app.show_start_page && y >= ed_top && y < ed_bottom {
                        let on_link = app.start_page_rects.iter().any(|(x0, y0, x1, y1, _)| x >= *x0 && x <= *x1 && y >= *y0 && y <= *y1);
                        let cur = if on_link { IDC_HAND } else { IDC_ARROW };
                        let _ = SetCursor(LoadCursorW(None, cur).unwrap_or_default());
                        return LRESULT(1);
                    }
                    if x >= app.dock_width() + GUTTER_W && x < ed_right && y >= ed_top && y < ed_bottom {
                        let _ = SetCursor(LoadCursorW(None, IDC_IBEAM).unwrap_or_default());
                        return LRESULT(1);
                    }
                    let _ = SetCursor(LoadCursorW(None, IDC_ARROW).unwrap_or_default());
                    return LRESULT(1);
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
                    } else if app.find.macro_repeat_mode {
                        let times = q.trim().parse::<usize>().unwrap_or(1);
                        app.hide_find_bar();
                        app.replay_macro_times(times);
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
            let ap = app.auto_pair;
            app.doc_mut().insert_char_with_autopair(&s, ap, now_ms());
            if !app.replaying_macro {
                app.macro_rec.record_char(&s);
            }
            if app.ac_visible {
                app.trigger_autocomplete();
            }
            app.ensure_caret_visible();
            app.update_title();
            app.caret_visible = true;
            app.redraw();
            LRESULT(0)
        }
        WM_MBUTTONDOWN => {
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
            let tab_top = app.toolbar_height() + app.md_toolbar_height();
            let tab_h = app.tabbar_height();
            if tab_h > 0.0 && y >= tab_top && y < tab_top + tab_h {
                for (x0, x1, idx) in app.tab_rects.clone() {
                    if x >= x0 && x <= x1 {
                        app.close_tab(idx);
                        break;
                    }
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let _ = SetFocus(hwnd);
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
            let tb_h = app.toolbar_height();
            let md_tb_h = app.md_toolbar_height();
            let tab_top = tb_h + md_tb_h;
            let tab_h = app.tabbar_height();
            let rl_h = app.ruler_height();
            let mm_w = app.minimap_width();
            let pv_w = app.md_preview_width();
            let hs_h = app.hscroll_height();
            let sb_h = app.statusbar_height();
            let (_, _, win_w, win_h) = app.client_dip();

            // 主工具条点击（支持下拉 ▾ 按钮弹窗）
            if tb_h > 0.0 && y < tb_h {
                if let Some(r) = app.toolbar_rects.iter().find(|r| x >= r.x0 && x <= r.x1).copied() {
                    if r.has_dropdown && x >= r.x1 - 11.0 {
                        let mut pt = POINT {
                            x: (r.x0 * scale) as i32,
                            y: (tb_h * scale) as i32,
                        };
                        let _ = ClientToScreen(hwnd, &mut pt);
                        if let Some(cmd) = menu::show_toolbar_dropdown(hwnd, pt.x, pt.y, r.id) {
                            app.handle_command(cmd);
                        }
                    } else {
                        app.handle_command(r.id);
                    }
                }
                return LRESULT(0);
            }

            // Markdown 第二行格式工具栏点击
            if md_tb_h > 0.0 && y >= tb_h && y < tb_h + md_tb_h {
                if let Some(mr) = app.md_toolbar_rects.iter().find(|r| x >= r.x0 && x <= r.x1).copied() {
                    app.handle_command(mr.id);
                }
                return LRESULT(0);
            }

            // 底部状态栏交互分段点击
            if sb_h > 0.0 && y >= win_h - sb_h {
                for (x0, x1, cmd) in app.status_hits.clone() {
                    if x >= x0 && x <= x1 {
                        app.handle_command(cmd);
                        return LRESULT(0);
                    }
                }
                return LRESULT(0);
            }

            // 顶部标签栏点击
            if tab_h > 0.0 && y >= tab_top && y < tab_top + tab_h {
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
                            app.show_start_page = false;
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
            let ed_bottom = (win_h - sb_h - panel_h - hs_h).max(ed_top);

            // 开始页热区点击
            if app.show_start_page && x >= dock_w && y >= ed_top && y < ed_bottom {
                for (x0, y0, x1, y1, act) in app.start_page_rects.clone() {
                    if x >= x0 && x <= x1 && y >= y0 && y <= y1 {
                        match act {
                            StartAction::Cmd(c) => app.handle_command(c),
                            StartAction::OpenPath(p) => app.open_path(&p),
                            StartAction::NewTemplate(syn) => {
                                app.show_start_page = false;
                                let n = app.tabs.len() + 1;
                                let mut d = Document::new_empty(&format!("未命名 {}", n));
                                d.apply_syntax(syn, &app.bundle);
                                app.tabs.push(d);
                                app.active = app.tabs.len() - 1;
                                app.update_title();
                                app.redraw();
                            }
                        }
                        break;
                    }
                }
                return LRESULT(0);
            }

            // 水平滚动条点击与拖拽
            if hs_h > 0.0 && y >= ed_bottom && y < ed_bottom + hs_h {
                if let Some((hs_x, _, h_thumb_x, h_thumb_w, max_x)) = app.hscroll_thumb_rect() {
                    let hs_right = win_w - SCROLLBAR_W - mm_w - pv_w;
                    if x >= hs_x && x < hs_x + SB_BTN_H {
                        let d = app.doc_mut();
                        d.scroll_x = (d.scroll_x - 48.0).max(0.0);
                        app.redraw();
                    } else if x > hs_right - SB_BTN_H && x <= hs_right {
                        let d = app.doc_mut();
                        d.scroll_x = (d.scroll_x + 48.0).min(max_x);
                        app.redraw();
                    } else if x >= h_thumb_x && x <= h_thumb_x + h_thumb_w {
                        app.dragging_hscroll = true;
                        app.hsb_drag_offset = x - h_thumb_x;
                        SetCapture(hwnd);
                    } else if x >= hs_x && x <= hs_right {
                        let track_w = (hs_right - hs_x - SB_BTN_H * 2.0 - h_thumb_w).max(1.0);
                        let ratio = ((x - (hs_x + SB_BTN_H) - h_thumb_w * 0.5) / track_w).clamp(0.0, 1.0);
                        app.doc_mut().scroll_x = ratio * max_x;
                        app.redraw();
                    }
                }
                return LRESULT(0);
            }

            // 内置 Markdown 预览窗格顶部按钮
            if pv_w > 0.0 && y >= ed_top && y < ed_top + 24.0 {
                let px1 = win_w - SCROLLBAR_W - mm_w;
                if x >= px1 - 30.0 && x <= px1 {
                    app.md_preview_visible = false;
                    app.redraw();
                    return LRESULT(0);
                } else if x >= px1 - 66.0 && x < px1 - 30.0 {
                    app.export_markdown_html();
                    return LRESULT(0);
                } else if x >= px1 - 104.0 && x < px1 - 66.0 {
                    app.open_web_preview();
                    return LRESULT(0);
                }
            }

            if panel_h > 0.0 && y >= ed_bottom && y < ed_bottom + panel_h {
                if y < ed_bottom + 24.0 {
                    if x > win_w - 80.0 {
                        app.panel_visible = false;
                    } else if x < 122.0 {
                        app.bottom_tab = dock::BottomTab::Search;
                        app.panel_scroll = 0.0;
                    } else if x < 214.0 {
                        app.bottom_tab = dock::BottomTab::Output;
                        app.panel_scroll = 0.0;
                    }
                    app.redraw();
                    return LRESULT(0);
                }
                if y >= ed_bottom + 26.0 && app.bottom_tab == dock::BottomTab::Search {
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

            let d_top = ed_top - rl_h;
            if dock_w > 0.0 && x < dock_w && y >= d_top && y < ed_bottom {
                if y < d_top + 28.0 {
                    let bw = dock_w / 7.0;
                    app.dock_tab = match (x / bw) as usize {
                        0 => dock::DockTab::Files,
                        1 => dock::DockTab::OpenTabs,
                        2 => dock::DockTab::Outline,
                        3 => dock::DockTab::Bookmarks,
                        4 => dock::DockTab::Snippets,
                        5 => dock::DockTab::Favorites,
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
                let idx = ((y - (d_top + 28.0) + app.dock_scroll) / row_h) as usize;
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
                            app.show_start_page = false;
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
                    dock::DockTab::Favorites => {
                        if let Some(fav) = app.app_state.favorites.get(idx).cloned() {
                            let p = Path::new(&fav);
                            if p.is_dir() {
                                app.workspace_dir = Some(p.to_path_buf());
                                app.dock_tab = dock::DockTab::Files;
                                app.refresh_tree();
                                app.refresh_git();
                                app.redraw();
                            } else if p.is_file() {
                                app.open_path(&fav);
                            }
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
                // 分屏焦点判定
                let editor_right = (win_w - SCROLLBAR_W - mm_w).max(dock_w + GUTTER_W + 40.0);
                if app.split_mode != SplitMode::None {
                    let in_split = match app.split_mode {
                        SplitMode::Vertical => x >= (dock_w + editor_right) * 0.5 && x < editor_right,
                        SplitMode::Horizontal => y >= (ed_top + ed_bottom) * 0.5,
                        SplitMode::None => false,
                    };
                    app.active_pane = if in_split { 1 } else { 0 };
                    if in_split {
                        app.redraw();
                        return LRESULT(0);
                    }
                }
                // 代码缩略图点击跳转与拖拽
                if mm_w > 0.0 && x >= editor_right && x < win_w - SCROLLBAR_W {
                    let ed_h = (ed_bottom - ed_top).max(1.0);
                    let total_h = app.total_content_height().max(ed_h);
                    let ratio = ((y - ed_top) / ed_h).clamp(0.0, 1.0);
                    app.doc_mut().scroll_y = ratio * (total_h - ed_h * 0.5).max(0.0);
                    app.dragging_minimap = true;
                    SetCapture(hwnd);
                    app.redraw();
                    return LRESULT(0);
                }
                if let Some((sb_x, sb_top, thumb_y, thumb_h, max_scroll)) = app.vscroll_thumb_rect() {
                    if x >= sb_x {
                        if y < sb_top + SB_BTN_H {
                            let lh = app.line_h;
                            let d = app.doc_mut();
                            d.scroll_y = (d.scroll_y - lh * 3.0).max(0.0);
                            app.redraw();
                        } else if y > ed_bottom - SB_BTN_H {
                            let lh = app.line_h;
                            let d = app.doc_mut();
                            d.scroll_y = (d.scroll_y + lh * 3.0).min(max_scroll);
                            app.redraw();
                        } else if y >= thumb_y && y <= thumb_y + thumb_h {
                            app.dragging_sb = true;
                            app.sb_drag_offset = y - thumb_y;
                            SetCapture(hwnd);
                        } else {
                            let ed_h = app.editor_height();
                            let track_span = (ed_h - SB_BTN_H * 2.0 - thumb_h).max(1.0);
                            let ratio = ((y - sb_top - SB_BTN_H - thumb_h * 0.5) / track_span).clamp(0.0, 1.0);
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
                if key_down(VK_CONTROL.0) {
                    if let Some(url) = app.doc().url_at(pos) {
                        app.open_external_url(&url);
                        return LRESULT(0);
                    }
                }
                app.ac_visible = false;
                if key_down(VK_MENU.0) {
                    app.col_drag_anchor = Some(pos);
                    let d = app.doc_mut();
                    d.extra_carets.clear();
                    d.move_caret(pos, false);
                } else {
                    app.col_drag_anchor = None;
                    let shift = key_down(VK_SHIFT.0);
                    app.doc_mut().move_caret(pos, shift);
                }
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
            let tb_h = app.toolbar_height();
            let tab_h = app.tabbar_height();
            if tab_h > 0.0 && y >= tb_h && y < tb_h + tab_h {
                for (x0, x1, idx) in app.tab_rects.clone() {
                    if x >= x0 && x <= x1 {
                        app.close_tab(idx);
                        return LRESULT(0);
                    }
                }
                return LRESULT(0);
            }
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
            if !app.tracking_mouse {
                let mut tme = TRACKMOUSEEVENT {
                    cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut tme);
                app.tracking_mouse = true;
            }
            let scale = (app.dpi / 96.0).max(1.0);
            let x = (lparam.0 & 0xffff) as i16 as f32 / scale;
            let y = ((lparam.0 >> 16) & 0xffff) as i16 as f32 / scale;
            let tb_h = app.toolbar_height();
            let md_tb_h = app.md_toolbar_height();
            if app.dragging_minimap {
                let ed_top = app.editor_top();
                let ed_h = app.editor_height().max(1.0);
                let total_h = app.total_content_height().max(ed_h);
                let ratio = ((y - ed_top) / ed_h).clamp(0.0, 1.0);
                app.doc_mut().scroll_y = ratio * (total_h - ed_h * 0.5).max(0.0);
                app.redraw();
            } else if app.dragging_hscroll {
                if let Some((hs_x, _, _, h_thumb_w, max_x)) = app.hscroll_thumb_rect() {
                    let (_, _, win_w, _) = app.client_dip();
                    let hs_right = win_w - SCROLLBAR_W - app.minimap_width() - app.md_preview_width();
                    let span = (hs_right - hs_x - SB_BTN_H * 2.0 - h_thumb_w).max(1.0);
                    let ratio = ((x - app.hsb_drag_offset - (hs_x + SB_BTN_H)) / span).clamp(0.0, 1.0);
                    app.doc_mut().scroll_x = ratio * max_x;
                    app.redraw();
                }
            } else if app.dragging_sb {
                if let Some((_, sb_top, _, thumb_h, max_scroll)) = app.vscroll_thumb_rect() {
                    let ed_h = app.editor_height();
                    let track_span = (ed_h - SB_BTN_H * 2.0 - thumb_h).max(1.0);
                    let ratio = ((y - app.sb_drag_offset - sb_top - SB_BTN_H) / track_span).clamp(0.0, 1.0);
                    app.doc_mut().scroll_y = ratio * max_scroll;
                    app.redraw();
                }
            } else if app.dragging {
                let pos = app.hit_test_editor(x, y);
                if let Some(anc) = app.col_drag_anchor {
                    let l0 = anc.line.min(pos.line);
                    let l1 = anc.line.max(pos.line);
                    let target_col = pos.col;
                    let d = app.doc_mut();
                    d.extra_carets.clear();
                    for li in l0..=l1 {
                        let max_c = d.lines[li].chars().count();
                        let col = target_col.min(max_c);
                        if li == pos.line {
                            d.caret = Pos { line: li, col };
                            d.anchor = d.caret;
                        } else {
                            d.extra_carets.push(Pos { line: li, col });
                        }
                    }
                    app.redraw();
                } else {
                    app.doc_mut().move_caret(pos, true);
                    app.ensure_caret_visible();
                    app.redraw();
                }
            } else if tb_h > 0.0 && y < tb_h {
                let mut changed = app.hover_md_tool_id.take().is_some() || app.hover_start_idx.take().is_some();
                if let Some(r) = app.toolbar_rects.iter().find(|r| x >= r.x0 && x <= r.x1).copied() {
                    if app.hover_tool_id != Some(r.id) {
                        app.hover_tool_id = Some(r.id);
                        app.hover_tool_tip = r.tip.to_string();
                        changed = true;
                    }
                } else if app.hover_tool_id.is_some() {
                    app.hover_tool_id = None;
                    app.hover_tool_tip.clear();
                    changed = true;
                }
                if changed {
                    app.redraw();
                }
            } else if md_tb_h > 0.0 && y >= tb_h && y < tb_h + md_tb_h {
                let mut changed = app.hover_tool_id.take().is_some() || app.hover_start_idx.take().is_some();
                if let Some(mr) = app.md_toolbar_rects.iter().find(|r| x >= r.x0 && x <= r.x1).copied() {
                    if app.hover_md_tool_id != Some(mr.id) {
                        app.hover_md_tool_id = Some(mr.id);
                        app.hover_tool_tip = mr.tip.to_string();
                        changed = true;
                    }
                } else if app.hover_md_tool_id.is_some() {
                    app.hover_md_tool_id = None;
                    app.hover_tool_tip.clear();
                    changed = true;
                }
                if changed {
                    app.redraw();
                }
            } else {
                let mut changed = false;
                if app.hover_tool_id.is_some() || app.hover_md_tool_id.is_some() {
                    app.hover_tool_id = None;
                    app.hover_md_tool_id = None;
                    app.hover_tool_tip.clear();
                    changed = true;
                }
                let next_start = if app.show_start_page {
                    app.start_page_rects
                        .iter()
                        .position(|(x0, y0, x1, y1, _)| x >= *x0 && x <= *x1 && y >= *y0 && y <= *y1)
                } else {
                    None
                };
                if app.hover_start_idx != next_start {
                    app.hover_start_idx = next_start;
                    changed = true;
                }
                if changed {
                    app.redraw();
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE | WM_NCMOUSEMOVE => {
            app.tracking_mouse = false;
            if app.hover_tool_id.is_some()
                || app.hover_md_tool_id.is_some()
                || app.hover_start_idx.is_some()
                || !app.hover_tool_tip.is_empty()
            {
                app.hover_tool_id = None;
                app.hover_md_tool_id = None;
                app.hover_start_idx = None;
                app.hover_tool_tip.clear();
                app.redraw();
            }
            if msg == WM_NCMOUSEMOVE {
                DefWindowProcW(hwnd, msg, wparam, lparam)
            } else {
                LRESULT(0)
            }
        }
        WM_LBUTTONUP => {
            if app.dragging || app.dragging_sb || app.dragging_minimap || app.dragging_hscroll {
                app.dragging = false;
                app.dragging_sb = false;
                app.dragging_minimap = false;
                app.dragging_hscroll = false;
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

            let tab_top = app.toolbar_height() + app.md_toolbar_height();
            let tab_h = app.tabbar_height();
            if tab_h > 0.0 && y >= tab_top && y < tab_top + tab_h {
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
            let rl_h = app.ruler_height();
            let dock_w = app.dock_width();
            let panel_h = app.panel_height();
            let sb_h = app.statusbar_height();
            let ed_bottom = (app.client_dip().3 - sb_h - panel_h).max(ed_top);
            let d_top = ed_top - rl_h;

            if dock_w > 0.0 && x < dock_w && y >= d_top + 28.0 && y < ed_bottom && app.dock_tab == dock::DockTab::Git {
                let row_h = 22.0f32;
                let idx = ((y - (d_top + 28.0) + app.dock_scroll) / row_h) as usize;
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

            let pv_w = app.md_preview_width();
            let (_, _, win_w, _) = app.client_dip();
            if pv_w > 0.0 && mx >= win_w - SCROLLBAR_W - app.minimap_width() - pv_w && mx < win_w - SCROLLBAR_W - app.minimap_width() && my >= ed_top && my < ed_bottom {
                app.md_preview_scroll = (app.md_preview_scroll - delta * 48.0).max(0.0);
                app.redraw();
            } else if dock_w > 0.0 && mx >= 0.0 && mx < dock_w && my >= ed_top && my < ed_bottom {
                app.dock_scroll = (app.dock_scroll - delta * 44.0).max(0.0);
                app.redraw();
            } else if panel_h > 0.0 && my >= ed_bottom && my < ed_bottom + panel_h {
                app.panel_scroll = (app.panel_scroll - delta * 40.0).max(0.0);
                app.redraw();
            } else if app.split_mode != SplitMode::None && app.active_pane == 1 {
                let lh = app.line_h;
                let max_y = (app.doc().lines.len() as f32 * lh).max(0.0);
                let d = app.doc_mut();
                d.split_scroll_y = (d.split_scroll_y - delta * lh * 3.0).clamp(0.0, max_y);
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
        dialogs::WM_APP_FIND_NEXT => { app.run_find_dlg_step(false); LRESULT(0) }
        dialogs::WM_APP_FIND_PREV => { app.run_find_dlg_step(true); LRESULT(0) }
        dialogs::WM_APP_FIND_ALL => { app.run_find_dlg_all(); LRESULT(0) }
        dialogs::WM_APP_REPLACE_ONE => { app.run_replace_one(); LRESULT(0) }
        dialogs::WM_APP_REPLACE_ALL => { app.run_replace_all(); LRESULT(0) }
        dialogs::WM_APP_FIND_CHANGED => {
            if let Some(ref dlg) = app.find_dlg {
                app.search_opts = dlg.read_options();
                if app.search_opts.incremental && !app.search_opts.query.is_empty() {
                    let opts = app.search_opts.clone();
                    if let Ok(Some((l, sc, ec))) = search::find_next_pos(&app.doc().lines, app.doc().caret.line, 0, false, &opts) {
                        let d = app.doc_mut();
                        d.anchor = Pos { line: l, col: sc };
                        d.caret = Pos { line: l, col: ec };
                        app.ensure_caret_visible();
                    }
                }
            }
            app.recompute_search_highlights();
            app.redraw();
            LRESULT(0)
        }
        dialogs::WM_APP_FIND_CLOSED => {
            app.search_highlights.clear();
            app.redraw();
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

        let title = to_wide("MiniEdit 2.3.0");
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
                if let Some(ref dlg) = app.find_dlg {
                    if windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(dlg.hwnd).as_bool() {
                        if msg.hwnd == dlg.hwnd || windows::Win32::UI::WindowsAndMessaging::IsChild(dlg.hwnd, msg.hwnd).as_bool() {
                            if msg.message == WM_KEYDOWN && msg.wParam.0 == 0x1B {
                                dlg.hide();
                                continue;
                            }
                            if msg.message == WM_KEYDOWN && msg.wParam.0 == 0x0D {
                                let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                                app.run_find_dlg_step(shift);
                                continue;
                            }
                            if windows::Win32::UI::WindowsAndMessaging::IsDialogMessageW(dlg.hwnd, &msg).as_bool() {
                                continue;
                            }
                        }
                    }
                }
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

struct SettingsResult {
    theme_idx: usize,
    zoom: i32,
    line_spacing_pct: u32,
    tab_size: usize,
    hide_single_tab: bool,
    show_ruler: bool,
    show_minimap: bool,
    auto_pair: bool,
    grayscale_aa: bool,
}

struct SettingsDlgState {
    done: bool,
    accepted: bool,
    cmb_theme: HWND,
    edt_zoom: HWND,
    edt_ls: HWND,
    edt_tab: HWND,
    chk_hide_tab: HWND,
    chk_ruler: HWND,
    chk_minimap: HWND,
    chk_autopair: HWND,
    chk_gray: HWND,
    result: SettingsResult,
}

unsafe extern "system" fn settings_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsDlgState;
    if msg == WM_COMMAND && !ptr.is_null() {
        let id = (wparam.0 & 0xffff) as usize;
        let st = &mut *ptr;
        if id == 1 {
            let get_num = |h: HWND, def: i32| -> i32 {
                let len = GetWindowTextLengthW(h);
                if len <= 0 {
                    return def;
                }
                let mut buf = vec![0u16; len as usize + 1];
                let got = GetWindowTextW(h, &mut buf);
                String::from_utf16_lossy(&buf[..got as usize]).trim().parse::<i32>().unwrap_or(def)
            };
            let is_chk = |h: HWND| -> bool { SendMessageW(h, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1 };
            let sel = SendMessageW(st.cmb_theme, 0x0147, WPARAM(0), LPARAM(0)).0;
            if sel >= 0 {
                st.result.theme_idx = sel as usize;
            }
            st.result.zoom = (get_num(st.edt_zoom, 14) - 14).clamp(-4, 12);
            st.result.line_spacing_pct = get_num(st.edt_ls, 155).clamp(125, 200) as u32;
            st.result.tab_size = get_num(st.edt_tab, 4).clamp(2, 8) as usize;
            st.result.hide_single_tab = is_chk(st.chk_hide_tab);
            st.result.show_ruler = is_chk(st.chk_ruler);
            st.result.show_minimap = is_chk(st.chk_minimap);
            st.result.auto_pair = is_chk(st.chk_autopair);
            st.result.grayscale_aa = is_chk(st.chk_gray);
            st.accepted = true;
            st.done = true;
            return LRESULT(0);
        } else if id == 2 {
            st.done = true;
            return LRESULT(0);
        }
    } else if msg == WM_CLOSE && !ptr.is_null() {
        (*ptr).done = true;
        return LRESULT(0);
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

#[allow(clippy::too_many_arguments)]
fn show_settings_dialog(
    parent: HWND,
    themes: &[String],
    cur_theme_idx: usize,
    zoom: i32,
    line_spacing_pct: u32,
    tab_size: usize,
    hide_single_tab: bool,
    show_ruler: bool,
    show_minimap: bool,
    auto_pair: bool,
    grayscale_aa: bool,
) -> Option<SettingsResult> {
    use windows::Win32::UI::WindowsAndMessaging::{
        BM_SETCHECK, CB_ADDSTRING, CB_SETCURSEL, CBS_DROPDOWNLIST, DestroyWindow,
        PeekMessageW, PM_REMOVE, WS_CAPTION, WS_POPUP, WS_SYSMENU, WS_VISIBLE,
        WS_VSCROLL as WSV,
    };
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cls = w!("MiniEditSettingsDlg");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(settings_wnd_proc),
            hInstance: hinst.into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(6 as _),
            lpszClassName: cls,
            ..Default::default()
        };
        let _ = RegisterClassExW(&wc);

        let dlg_w = 390;
        let dlg_h = 335;
        let dlg = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            cls,
            w!("设置 / 首选项"),
            WS_POPUP | WS_CAPTION | WS_SYSMENU | WS_VISIBLE,
            260, 180, dlg_w, dlg_h,
            parent,
            None,
            hinst,
            None,
        ).ok()?;

        let mk_lbl = |txt: &str, x: i32, y: i32, w: i32| {
            let wt = to_wide(txt);
            let _ = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("STATIC"),
                PCWSTR(wt.as_ptr()),
                WS_CHILD | WS_VISIBLE,
                x, y, w, 22,
                dlg, None, hinst, None,
            );
        };
        let mk_chk = |txt: &str, x: i32, y: i32, w: i32, checked: bool| -> HWND {
            let wt = to_wide(txt);
            let h = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("BUTTON"),
                PCWSTR(wt.as_ptr()),
                WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                x, y, w, 22,
                dlg, None, hinst, None,
            ).unwrap_or_default();
            if checked {
                let _ = SendMessageW(h, BM_SETCHECK, WPARAM(1), LPARAM(0));
            }
            h
        };
        let mk_edt = |val: &str, x: i32, y: i32, w: i32| -> HWND {
            let wt = to_wide(val);
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("EDIT"),
                PCWSTR(wt.as_ptr()),
                WS_CHILD | WS_VISIBLE | WS_BORDER | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(ES_AUTOHSCROLL as u32),
                x, y, w, 24,
                dlg, None, hinst, None,
            ).unwrap_or_default()
        };

        mk_lbl("配色主题：", 22, 22, 90);
        let cmb_theme = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("COMBOBOX"),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WSV | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(CBS_DROPDOWNLIST as u32),
            120, 20, 236, 220,
            dlg, None, hinst, None,
        ).unwrap_or_default();
        for t in themes {
            let lbl = to_wide(&menu::theme_display_name(t));
            let _ = SendMessageW(cmb_theme, CB_ADDSTRING, WPARAM(0), LPARAM(lbl.as_ptr() as isize));
        }
        let _ = SendMessageW(cmb_theme, CB_SETCURSEL, WPARAM(cur_theme_idx), LPARAM(0));

        mk_lbl("字号 (px)：", 22, 58, 90);
        let edt_zoom = mk_edt(&(14 + zoom).max(9).to_string(), 120, 56, 76);

        mk_lbl("行距 (%)：", 214, 58, 70);
        let edt_ls = mk_edt(&line_spacing_pct.to_string(), 286, 56, 70);

        mk_lbl("Tab 宽度：", 22, 94, 90);
        let edt_tab = mk_edt(&tab_size.to_string(), 120, 92, 76);

        let chk_hide_tab = mk_chk("单文件时自动隐藏标签栏", 24, 130, 320, hide_single_tab);
        let chk_ruler = mk_chk("显示横向列标尺", 24, 156, 320, show_ruler);
        let chk_minimap = mk_chk("显示右侧代码缩略图", 24, 182, 320, show_minimap);
        let chk_autopair = mk_chk("自动配对括号与引号", 24, 208, 320, auto_pair);
        let chk_gray = mk_chk("深色主题灰度平滑渲染 (DirectWrite)", 24, 234, 320, grayscale_aa);

        let _ = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!("确定"),
            WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            174, 266, 86, 28,
            dlg, windows::Win32::UI::WindowsAndMessaging::HMENU(1 as _), hinst, None,
        );
        let _ = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            w!("取消"),
            WS_CHILD | WS_VISIBLE | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            270, 266, 86, 28,
            dlg, windows::Win32::UI::WindowsAndMessaging::HMENU(2 as _), hinst, None,
        );

        let mut st = SettingsDlgState {
            done: false,
            accepted: false,
            cmb_theme,
            edt_zoom,
            edt_ls,
            edt_tab,
            chk_hide_tab,
            chk_ruler,
            chk_minimap,
            chk_autopair,
            chk_gray,
            result: SettingsResult {
                theme_idx: cur_theme_idx,
                zoom,
                line_spacing_pct,
                tab_size,
                hide_single_tab,
                show_ruler,
                show_minimap,
                auto_pair,
                grayscale_aa,
            },
        };
        SetWindowLongPtrW(dlg, GWLP_USERDATA, &mut st as *mut _ as isize);
        let _ = EnableWindow(parent, false);
        let mut msg = MSG::default();
        while !st.done {
            if PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            } else {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let _ = EnableWindow(parent, true);
        let _ = DestroyWindow(dlg);
        let _ = SetFocus(parent);
        if st.accepted { Some(st.result) } else { None }
    }
}
