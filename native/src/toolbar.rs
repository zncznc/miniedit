// 主工具条定义与布局（26 项高频按钮 + 分组分隔线，全部使用清晰可渲染文本/符号）

use crate::menu;

pub const TOOLBAR_H: f32 = 30.0;

#[derive(Clone, Copy, Debug)]
pub enum ToolItem {
    Sep,
    Btn {
        id: usize,
        icon: &'static str,
        tip: &'static str,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct ToolRect {
    pub x0: f32,
    pub x1: f32,
    pub id: usize,
    pub icon: &'static str,
    pub tip: &'static str,
}

const ITEMS: &[ToolItem] = &[
    ToolItem::Btn { id: menu::ID_FILE_NEW, icon: "新", tip: "新建空白文档 (Ctrl+N)" },
    ToolItem::Btn { id: menu::ID_FILE_OPEN, icon: "开", tip: "打开文件 (Ctrl+O)" },
    ToolItem::Btn { id: menu::ID_FILE_SAVE, icon: "存", tip: "保存当前文档 (Ctrl+S)" },
    ToolItem::Btn { id: menu::ID_FILE_SAVE_AS, icon: "另", tip: "另存为 (Ctrl+Shift+S)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_UNDO, icon: "撤", tip: "撤销 (Ctrl+Z)" },
    ToolItem::Btn { id: menu::ID_EDIT_REDO, icon: "重", tip: "重做 (Ctrl+Y)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_CUT, icon: "剪", tip: "剪切 (Ctrl+X)" },
    ToolItem::Btn { id: menu::ID_EDIT_COPY, icon: "复", tip: "复制 (Ctrl+C)" },
    ToolItem::Btn { id: menu::ID_EDIT_PASTE, icon: "粘", tip: "粘贴 (Ctrl+V)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_VIEW_WORD_WRAP, icon: "折", tip: "切换自动换行 (Alt+Z)" },
    ToolItem::Btn { id: menu::ID_EDIT_LINE_COMMENT, icon: "//", tip: "切换单行注释 (Ctrl+/)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_FIND_OPEN, icon: "找", tip: "查找 (Ctrl+F)" },
    ToolItem::Btn { id: menu::ID_FIND_ALL, icon: "全", tip: "查找全部（当前文件）" },
    ToolItem::Btn { id: menu::ID_FIND_REPLACE, icon: "替", tip: "替换 (Ctrl+H)" },
    ToolItem::Btn { id: menu::ID_FIND_IN_FILES, icon: "搜", tip: "在文件夹中查找 (Ctrl+Shift+F)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_EDIT_HEX_MODE, icon: "HEX", tip: "切换十六进制视图" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_MACRO_RECORD, icon: "录", tip: "开始/停止录制宏 (Ctrl+Shift+R)" },
    ToolItem::Btn { id: menu::ID_MACRO_PLAY, icon: "播", tip: "回放宏 (Ctrl+Shift+P)" },
    ToolItem::Sep,
    ToolItem::Btn { id: menu::ID_VIEW_MINIMAP, icon: "图", tip: "显示/隐藏代码缩略图" },
    ToolItem::Btn { id: menu::ID_VIEW_RULER, icon: "尺", tip: "显示/隐藏列标尺" },
    ToolItem::Btn { id: menu::ID_VIEW_SPLIT_V, icon: "分", tip: "切换垂直分屏" },
    ToolItem::Btn { id: menu::ID_VIEW_TOGGLE_DARK, icon: "暗", tip: "切换深色/浅色主题 (Ctrl+Alt+D)" },
    ToolItem::Btn { id: menu::ID_DOCK_TOGGLE, icon: "栏", tip: "显示/隐藏侧栏 (Ctrl+B)" },
    ToolItem::Btn { id: menu::ID_DOCK_GIT, icon: "Git", tip: "打开 Git 面板 (Ctrl+Shift+G)" },
    ToolItem::Btn { id: menu::ID_DOC_WEB_PREVIEW, icon: "览", tip: "外部浏览器预览 Markdown/HTML" },
    ToolItem::Btn { id: menu::ID_VIEW_STARTPAGE, icon: "始", tip: "显示/隐藏开始页" },
];

pub fn main_toolbar_items() -> &'static [ToolItem] {
    ITEMS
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
            ToolItem::Btn { id, icon, tip } => {
                let bw = if icon.len() >= 3 && icon.is_ascii() {
                    34.0
                } else {
                    26.0
                };
                if x + bw > right_limit {
                    break;
                }
                rects.push(ToolRect {
                    x0: x,
                    x1: x + bw,
                    id,
                    icon,
                    tip,
                });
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
        assert!(rects.len() >= 20);
        assert!(!seps.is_empty());
        for w in rects.windows(2) {
            assert!(w[0].x1 <= w[1].x0, "toolbar buttons overlap");
        }
    }
}
