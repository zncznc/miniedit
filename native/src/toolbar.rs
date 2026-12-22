// 主工具条定义与布局（26 项高频多色矢量图标按钮 + 分组分隔线）

use crate::icons::IconKind;
use crate::menu;

pub const TOOLBAR_H: f32 = 30.0;
pub const MD_TOOLBAR_H: f32 = 26.0;

#[derive(Clone, Copy, Debug)]
pub enum ToolItem {
    Sep,
    Btn {
        id: usize,
        icon: IconKind,
        tip: &'static str,
        has_dropdown: bool,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct ToolRect {
    pub x0: f32,
    pub x1: f32,
    pub id: usize,
    pub icon: IconKind,
    pub tip: &'static str,
    pub has_dropdown: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum MdToolGlyph {
    Bold,
    Italic,
    Underline,
    H(u8),
    Toc,
    Icon(IconKind),
}

#[derive(Clone, Copy, Debug)]
pub enum MdToolItem {
    Sep,
    Btn {
        id: usize,
        glyph: MdToolGlyph,
        tip: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct MdToolRect {
    pub x0: f32,
    pub x1: f32,
    pub id: usize,
    pub glyph: MdToolGlyph,
    pub tip: &'static str,
}

const ITEMS: &[ToolItem] = &[
    ToolItem::Btn { id: menu::ID_FILE_NEW, icon: IconKind::New, tip: "新建空白文档 (Ctrl+N)", has_dropdown: true },
    ToolItem::Btn { id: menu::ID_FILE_OPEN, icon: IconKind::Open, tip: "打开文件 (Ctrl+O)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_FILE_SAVE, icon: IconKind::Save, tip: "保存当前文档 (Ctrl+S)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_FILE_SAVE_AS, icon: IconKind::SaveAs, tip: "另存为 (Ctrl+Shift+S)", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_UNDO, icon: IconKind::Undo, tip: "撤销 (Ctrl+Z)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_EDIT_REDO, icon: IconKind::Redo, tip: "重做 (Ctrl+Y)", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_CUT, icon: IconKind::Cut, tip: "剪切 (Ctrl+X)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_EDIT_COPY, icon: IconKind::Copy, tip: "复制 (Ctrl+C)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_EDIT_PASTE, icon: IconKind::Paste, tip: "粘贴 (Ctrl+V)", has_dropdown: true },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_VIEW_WORD_WRAP, icon: IconKind::WordWrap, tip: "切换自动换行 (Alt+Z)", has_dropdown: true },
    ToolItem::Btn { id: menu::ID_EDIT_LINE_COMMENT, icon: IconKind::Comment, tip: "切换单行注释 (Ctrl+/)", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_FIND_OPEN, icon: IconKind::Find, tip: "查找 (Ctrl+F)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_FIND_ALL, icon: IconKind::FindAll, tip: "查找全部（当前文件）", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_FIND_REPLACE, icon: IconKind::Replace, tip: "替换 (Ctrl+H)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_FIND_IN_FILES, icon: IconKind::FindInFiles, tip: "在文件夹中查找 (Ctrl+Shift+F)", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_HEX_MODE, icon: IconKind::Hex, tip: "切换十六进制视图", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_MACRO_RECORD, icon: IconKind::MacroRec, tip: "开始/停止录制宏 (Ctrl+Shift+R)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_MACRO_PLAY, icon: IconKind::MacroPlay, tip: "回放宏 (Ctrl+Shift+P)", has_dropdown: false },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_VIEW_MINIMAP, icon: IconKind::MiniMap, tip: "显示/隐藏代码缩略图", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_VIEW_RULER, icon: IconKind::Ruler, tip: "显示/隐藏列标尺", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_VIEW_SPLIT_V, icon: IconKind::SplitView, tip: "切换垂直分屏", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_VIEW_TOGGLE_DARK, icon: IconKind::ThemeDark, tip: "切换深色/浅色主题 (Ctrl+Alt+D)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_DOCK_TOGGLE, icon: IconKind::Dock, tip: "显示/隐藏侧栏 (Ctrl+B)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_DOCK_GIT, icon: IconKind::Git, tip: "打开 Git 面板 (Ctrl+Shift+G)", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_DOC_WEB_PREVIEW, icon: IconKind::WebPreview, tip: "外部浏览器预览 Markdown/HTML", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_TOOLS_SETTINGS, icon: IconKind::Settings, tip: "设置 / 首选项", has_dropdown: false },
    ToolItem::Btn { id: menu::ID_VIEW_STARTPAGE, icon: IconKind::StartPage, tip: "显示/隐藏开始页", has_dropdown: false },
];

const MD_ITEMS: &[MdToolItem] = &[
    MdToolItem::Btn { id: menu::ID_MD_BOLD, glyph: MdToolGlyph::Bold, tip: "加粗 (**文本**)" },
    MdToolItem::Btn { id: menu::ID_MD_ITALIC, glyph: MdToolGlyph::Italic, tip: "倾斜 (*文本*)" },
    MdToolItem::Btn { id: menu::ID_MD_UNDERLINE, glyph: MdToolGlyph::Underline, tip: "下划线 (<u>文本</u>)" },
    MdToolItem::Sep,
    MdToolItem::Btn { id: menu::ID_MD_HEADING_1, glyph: MdToolGlyph::H(1), tip: "一级标题 (#)" },
    MdToolItem::Btn { id: menu::ID_MD_HEADING_2, glyph: MdToolGlyph::H(2), tip: "二级标题 (##)" },
    MdToolItem::Btn { id: menu::ID_MD_HEADING_3, glyph: MdToolGlyph::H(3), tip: "三级标题 (###)" },
    MdToolItem::Btn { id: menu::ID_MD_HEADING_4, glyph: MdToolGlyph::H(4), tip: "四级标题 (####)" },
    MdToolItem::Btn { id: menu::ID_MD_HEADING_5, glyph: MdToolGlyph::H(5), tip: "五级标题 (#####)" },
    MdToolItem::Btn { id: menu::ID_MD_HEADING_6, glyph: MdToolGlyph::H(6), tip: "六级标题 (######)" },
    MdToolItem::Sep,
    MdToolItem::Btn { id: menu::ID_MD_LINK, glyph: MdToolGlyph::Icon(IconKind::MdLink), tip: "插入链接 ([文本](url))" },
    MdToolItem::Btn { id: menu::ID_MD_IMAGE, glyph: MdToolGlyph::Icon(IconKind::MdImage), tip: "插入图片 (![alt](url))" },
    MdToolItem::Btn { id: menu::ID_MD_HR, glyph: MdToolGlyph::Icon(IconKind::MdHr), tip: "插入水平分割线 (---)" },
    MdToolItem::Btn { id: menu::ID_MD_CODE, glyph: MdToolGlyph::Icon(IconKind::MdCode), tip: "行内代码 / 代码块" },
    MdToolItem::Sep,
    MdToolItem::Btn { id: menu::ID_MD_UL, glyph: MdToolGlyph::Icon(IconKind::MdUl), tip: "切换无序列表 (- )" },
    MdToolItem::Btn { id: menu::ID_MD_OL, glyph: MdToolGlyph::Icon(IconKind::MdOl), tip: "切换有序列表 (1. )" },
    MdToolItem::Btn { id: menu::ID_MD_TOGGLE_TASK, glyph: MdToolGlyph::Icon(IconKind::MdTask), tip: "切换未完成任务 (- [ ])" },
    MdToolItem::Btn { id: menu::ID_MD_TASK_DONE, glyph: MdToolGlyph::Icon(IconKind::MdTaskDone), tip: "切换已完成任务 (- [x])" },
    MdToolItem::Btn { id: menu::ID_MD_QUOTE, glyph: MdToolGlyph::Icon(IconKind::MdQuote), tip: "切换引用块 (> )" },
    MdToolItem::Btn { id: menu::ID_MD_TOC, glyph: MdToolGlyph::Toc, tip: "生成并插入目录 (TOC)" },
    MdToolItem::Sep,
    MdToolItem::Btn { id: menu::ID_MD_INSERT_TABLE, glyph: MdToolGlyph::Icon(IconKind::MdTable), tip: "插入 3×3 Markdown 表格" },
    MdToolItem::Btn { id: menu::ID_MD_FORMAT_TABLE, glyph: MdToolGlyph::Icon(IconKind::MdFormatTable), tip: "格式化对齐 Markdown 表格" },
    MdToolItem::Sep,
    MdToolItem::Btn { id: menu::ID_MD_PREVIEW_PANE, glyph: MdToolGlyph::Icon(IconKind::MdPreviewPane), tip: "切换内置分屏实时预览" },
    MdToolItem::Btn { id: menu::ID_DOC_WEB_PREVIEW, glyph: MdToolGlyph::Icon(IconKind::WebPreview), tip: "外部浏览器预览" },
    MdToolItem::Btn { id: menu::ID_MD_EXPORT_HTML, glyph: MdToolGlyph::Icon(IconKind::ExportHtml), tip: "导出为独立 HTML 文件..." },
];

pub fn main_toolbar_items() -> &'static [ToolItem] {
    ITEMS
}

pub fn md_toolbar_items() -> &'static [MdToolItem] {
    MD_ITEMS
}

pub fn layout_toolbar(width: f32) -> (Vec<ToolRect>, Vec<f32>) {
    let mut rects = Vec::new();
    let mut seps = Vec::new();
    let mut x = 6.0f32;
    let right_limit = (width - 6.0).max(0.0);
    for item in main_toolbar_items() {
        match *item {
            ToolItem::Sep => {
                if x + 9.0 > right_limit {
                    break;
                }
                seps.push(x + 4.0);
                x += 9.0;
            }
            ToolItem::Btn { id, icon, tip, has_dropdown } => {
                let bw = if has_dropdown { 34.0 } else { 26.0 };
                if x + bw > right_limit {
                    break;
                }
                rects.push(ToolRect {
                    x0: x,
                    x1: x + bw,
                    id,
                    icon,
                    tip,
                    has_dropdown,
                });
                x += bw + 2.0;
            }
        }
    }
    (rects, seps)
}

pub fn layout_md_toolbar(width: f32) -> (Vec<MdToolRect>, Vec<f32>) {
    let mut rects = Vec::new();
    let mut seps = Vec::new();
    let mut x = 6.0f32;
    let right_limit = (width - 6.0).max(0.0);
    for item in md_toolbar_items() {
        match *item {
            MdToolItem::Sep => {
                if x + 8.0 > right_limit {
                    break;
                }
                seps.push(x + 3.5);
                x += 8.0;
            }
            MdToolItem::Btn { id, glyph, tip } => {
                let bw = match glyph {
                    MdToolGlyph::Toc => 34.0,
                    MdToolGlyph::H(_) => 24.0,
                    _ => 24.0,
                };
                if x + bw > right_limit {
                    break;
                }
                rects.push(MdToolRect { x0: x, x1: x + bw, id, glyph, tip });
                x += bw + 2.0;
            }
        }
    }
    (rects, seps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toolbar_layout_non_overlapping() {
        let (rects, seps) = layout_toolbar(1200.0);
        assert!(rects.len() >= 25);
        assert!(!seps.is_empty());
        for w in rects.windows(2) {
            assert!(w[0].x1 <= w[1].x0, "toolbar buttons overlap");
        }
        let (md_rects, md_seps) = layout_md_toolbar(1200.0);
        assert!(md_rects.len() >= 20);
        assert!(!md_seps.is_empty());
        for w in md_rects.windows(2) {
            assert!(w[0].x1 <= w[1].x0, "md toolbar buttons overlap");
        }
    }
}
