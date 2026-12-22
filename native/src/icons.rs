// 原生 Direct2D 16×16 多色矢量图标渲染器（零外部位图资源，DPI 无关，自适应浅/深主题）

use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_BEGIN_HOLLOW,
    D2D1_FIGURE_END_CLOSED, D2D1_FIGURE_END_OPEN, D2D_POINT_2F, D2D_RECT_F,
};
use windows::Win32::Graphics::Direct2D::{
    ID2D1Factory, ID2D1RenderTarget, ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
    D2D1_ELLIPSE, D2D1_ROUNDED_RECT,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconKind {
    New,
    Open,
    OpenFolder,
    Save,
    SaveAs,
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    WordWrap,
    Comment,
    Find,
    FindAll,
    Replace,
    FindInFiles,
    Hex,
    MacroRec,
    MacroPlay,
    MiniMap,
    Ruler,
    SplitView,
    ThemeDark,
    Dock,
    Git,
    WebPreview,
    StartPage,
    MdLink,
    MdImage,
    MdHr,
    MdCode,
    MdUl,
    MdOl,
    MdTask,
    MdTaskDone,
    MdQuote,
    MdTable,
    MdFormatTable,
    MdPreviewPane,
    ExportHtml,
    Settings,
}

#[cfg(test)]
pub const ALL_ICONS: [IconKind; 41] = [
    IconKind::New,
    IconKind::Open,
    IconKind::OpenFolder,
    IconKind::Save,
    IconKind::SaveAs,
    IconKind::Undo,
    IconKind::Redo,
    IconKind::Cut,
    IconKind::Copy,
    IconKind::Paste,
    IconKind::WordWrap,
    IconKind::Comment,
    IconKind::Find,
    IconKind::FindAll,
    IconKind::Replace,
    IconKind::FindInFiles,
    IconKind::Hex,
    IconKind::MacroRec,
    IconKind::MacroPlay,
    IconKind::MiniMap,
    IconKind::Ruler,
    IconKind::SplitView,
    IconKind::ThemeDark,
    IconKind::Dock,
    IconKind::Git,
    IconKind::WebPreview,
    IconKind::StartPage,
    IconKind::MdLink,
    IconKind::MdImage,
    IconKind::MdHr,
    IconKind::MdCode,
    IconKind::MdUl,
    IconKind::MdOl,
    IconKind::MdTask,
    IconKind::MdTaskDone,
    IconKind::MdQuote,
    IconKind::MdTable,
    IconKind::MdFormatTable,
    IconKind::MdPreviewPane,
    IconKind::ExportHtml,
    IconKind::Settings,
];

#[inline]
fn col(hex: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((hex >> 16) & 0xff) as f32 / 255.0,
        g: ((hex >> 8) & 0xff) as f32 / 255.0,
        b: (hex & 0xff) as f32 / 255.0,
        a,
    }
}

struct Pen<'a> {
    d2d: &'a ID2D1Factory,
    rt: &'a ID2D1RenderTarget,
    ox: f32,
    oy: f32,
}

impl<'a> Pen<'a> {
    unsafe fn brush(&self, hex: u32, a: f32) -> Option<ID2D1SolidColorBrush> {
        self.rt.CreateSolidColorBrush(&col(hex, a), None).ok()
    }

    unsafe fn fill_rect(&self, x: f32, y: f32, w: f32, h: f32, hex: u32, a: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.FillRectangle(
                &D2D_RECT_F {
                    left: self.ox + x,
                    top: self.oy + y,
                    right: self.ox + x + w,
                    bottom: self.oy + y + h,
                },
                &b,
            );
        }
    }

    unsafe fn stroke_rect(&self, x: f32, y: f32, w: f32, h: f32, hex: u32, a: f32, sw: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.DrawRectangle(
                &D2D_RECT_F {
                    left: self.ox + x,
                    top: self.oy + y,
                    right: self.ox + x + w,
                    bottom: self.oy + y + h,
                },
                &b,
                sw,
                None,
            );
        }
    }

    unsafe fn fill_rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, hex: u32, a: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: self.ox + x,
                        top: self.oy + y,
                        right: self.ox + x + w,
                        bottom: self.oy + y + h,
                    },
                    radiusX: r,
                    radiusY: r,
                },
                &b,
            );
        }
    }

    unsafe fn stroke_rrect(&self, x: f32, y: f32, w: f32, h: f32, r: f32, hex: u32, a: f32, sw: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.DrawRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: self.ox + x,
                        top: self.oy + y,
                        right: self.ox + x + w,
                        bottom: self.oy + y + h,
                    },
                    radiusX: r,
                    radiusY: r,
                },
                &b,
                sw,
                None,
            );
        }
    }

    unsafe fn fill_ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, hex: u32, a: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: self.ox + cx, y: self.oy + cy },
                    radiusX: rx,
                    radiusY: ry,
                },
                &b,
            );
        }
    }

    unsafe fn stroke_ellipse(&self, cx: f32, cy: f32, rx: f32, ry: f32, hex: u32, a: f32, sw: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: D2D_POINT_2F { x: self.ox + cx, y: self.oy + cy },
                    radiusX: rx,
                    radiusY: ry,
                },
                &b,
                sw,
                None,
            );
        }
    }

    unsafe fn line(&self, x0: f32, y0: f32, x1: f32, y1: f32, hex: u32, a: f32, sw: f32) {
        if let Some(b) = self.brush(hex, a) {
            self.rt.DrawLine(
                D2D_POINT_2F { x: self.ox + x0, y: self.oy + y0 },
                D2D_POINT_2F { x: self.ox + x1, y: self.oy + y1 },
                &b,
                sw,
                None,
            );
        }
    }

    unsafe fn fill_poly(&self, pts: &[(f32, f32)], hex: u32, a: f32) {
        if pts.len() < 3 {
            return;
        }
        let Ok(geo) = self.d2d.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = geo.Open() else {
            return;
        };
        sink.BeginFigure(
            D2D_POINT_2F { x: self.ox + pts[0].0, y: self.oy + pts[0].1 },
            D2D1_FIGURE_BEGIN_FILLED,
        );
        let rest: Vec<D2D_POINT_2F> = pts[1..]
            .iter()
            .map(|(px, py)| D2D_POINT_2F { x: self.ox + *px, y: self.oy + *py })
            .collect();
        sink.AddLines(&rest);
        sink.EndFigure(D2D1_FIGURE_END_CLOSED);
        if sink.Close().is_ok() {
            if let Some(b) = self.brush(hex, a) {
                self.rt.FillGeometry(&geo, &b, None);
            }
        }
    }

    unsafe fn stroke_poly(&self, pts: &[(f32, f32)], closed: bool, hex: u32, a: f32, sw: f32) {
        if pts.len() < 2 {
            return;
        }
        let Ok(geo) = self.d2d.CreatePathGeometry() else {
            return;
        };
        let Ok(sink) = geo.Open() else {
            return;
        };
        sink.BeginFigure(
            D2D_POINT_2F { x: self.ox + pts[0].0, y: self.oy + pts[0].1 },
            D2D1_FIGURE_BEGIN_HOLLOW,
        );
        let rest: Vec<D2D_POINT_2F> = pts[1..]
            .iter()
            .map(|(px, py)| D2D_POINT_2F { x: self.ox + *px, y: self.oy + *py })
            .collect();
        sink.AddLines(&rest);
        sink.EndFigure(if closed {
            D2D1_FIGURE_END_CLOSED
        } else {
            D2D1_FIGURE_END_OPEN
        });
        if sink.Close().is_ok() {
            if let Some(b) = self.brush(hex, a) {
                self.rt.DrawGeometry(&geo, &b, sw, None);
            }
        }
    }

    unsafe fn draw_pencil(&self, x: f32, y: f32) {
        // 小型斜向金黄铅笔叠加（用于新建/另存为）
        let body = [(x + 4.8, y + 0.4), (x + 6.8, y + 2.4), (x + 2.2, y + 7.0), (x + 0.2, y + 5.0)];
        self.fill_poly(&body, 0xF7C948, 1.0);
        self.stroke_poly(&body, true, 0x9C6B00, 1.0, 0.85);
        self.fill_poly(&[(x + 0.2, y + 5.0), (x + 2.2, y + 7.0), (x - 0.6, y + 7.6)], 0xFFE3B3, 1.0);
        self.line(x - 0.6, y + 7.6, x + 0.4, y + 6.6, 0x4A3B32, 1.0, 1.1);
        self.fill_poly(&[(x + 4.8, y + 0.4), (x + 6.8, y + 2.4), (x + 7.5, y + 1.6), (x + 5.5, y - 0.4)], 0xEA6B66, 1.0);
    }

    unsafe fn draw_page(&self, x: f32, y: f32, w: f32, h: f32, dark: bool) {
        let fill = if dark { 0x353942 } else { 0xFFFFFF };
        let edge = if dark { 0x9DA6B5 } else { 0x6F7A8A };
        let fold = if dark { 0x4B5260 } else { 0xE1E6EE };
        let pts = [(x, y), (x + w - 3.0, y), (x + w, y + 3.0), (x + w, y + h), (x, y + h)];
        self.fill_poly(&pts, fill, 1.0);
        self.stroke_poly(&pts, true, edge, 1.0, 1.0);
        self.fill_poly(&[(x + w - 3.0, y), (x + w, y + 3.0), (x + w - 3.0, y + 3.0)], fold, 1.0);
        self.stroke_poly(&[(x + w - 3.0, y), (x + w - 3.0, y + 3.0), (x + w, y + 3.0)], false, edge, 0.9, 0.9);
    }
}

pub fn draw_icon(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    kind: IconKind,
    cx: f32,
    cy: f32,
    dark: bool,
    active: bool,
) {
    let ox = (cx - 8.0).round();
    let oy = (cy - 8.0).round();
    let p = Pen { d2d, rt, ox, oy };
    let ink = if dark { 0xCBD5E1 } else { 0x4A5568 };
    let muted = if dark { 0x7A8699 } else { 0x9AA5B4 };

    unsafe {
        let prev_aa = rt.GetAntialiasMode();
        rt.SetAntialiasMode(D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        match kind {
            IconKind::New => {
                p.draw_page(2.0, 1.5, 10.5, 13.0, dark);
                p.line(4.0, 5.5, 8.8, 5.5, muted, 0.85, 0.9);
                p.line(4.0, 8.0, 7.6, 8.0, muted, 0.85, 0.9);
                p.draw_pencil(7.8, 7.2);
            }
            IconKind::Open => {
                // 打开的蓝色文件夹
                p.fill_poly(
                    &[(1.5, 4.0), (5.8, 4.0), (7.0, 5.5), (12.8, 5.5), (12.8, 12.8), (1.5, 12.8)],
                    if dark { 0x3A6EA5 } else { 0x6AAFE6 },
                    1.0,
                );
                p.stroke_poly(
                    &[(1.5, 4.0), (5.8, 4.0), (7.0, 5.5), (12.8, 5.5), (12.8, 12.8), (1.5, 12.8)],
                    true,
                    if dark { 0x6AAFE6 } else { 0x2F669E },
                    1.0,
                    0.95,
                );
                // 纸边透出
                p.fill_rect(3.5, 5.8, 7.8, 2.2, 0xF8FAFC, 0.95);
                // 前翻盖
                p.fill_poly(
                    &[(3.4, 7.5), (14.7, 7.5), (12.8, 13.0), (1.5, 13.0)],
                    if dark { 0x58A6FF } else { 0x8CC5F3 },
                    1.0,
                );
                p.stroke_poly(
                    &[(3.4, 7.5), (14.7, 7.5), (12.8, 13.0), (1.5, 13.0)],
                    true,
                    if dark { 0x8CC5F3 } else { 0x2F669E },
                    1.0,
                    0.95,
                );
            }
            IconKind::OpenFolder => {
                p.fill_poly(
                    &[(1.5, 3.5), (5.8, 3.5), (7.0, 5.0), (13.0, 5.0), (13.0, 12.5), (1.5, 12.5)],
                    if dark { 0xC6973D } else { 0xF3CA62 },
                    1.0,
                );
                p.stroke_poly(
                    &[(1.5, 3.5), (5.8, 3.5), (7.0, 5.0), (13.0, 5.0), (13.0, 12.5), (1.5, 12.5)],
                    true,
                    if dark { 0xE7C572 } else { 0xB7861B },
                    1.0,
                    0.95,
                );
                p.fill_ellipse(11.8, 11.4, 3.2, 3.2, 0x2DA44E, 1.0);
                p.stroke_ellipse(11.8, 11.4, 3.2, 3.2, 0x1A7F37, 1.0, 0.8);
                p.line(11.8, 9.6, 11.8, 13.2, 0xFFFFFF, 1.0, 1.3);
                p.line(10.0, 11.4, 13.6, 11.4, 0xFFFFFF, 1.0, 1.3);
            }
            IconKind::Save => {
                // 蓝色经典软盘
                let body = [(2.0, 2.0), (12.0, 2.0), (14.0, 4.0), (14.0, 14.0), (2.0, 14.0)];
                p.fill_poly(&body, if dark { 0x2B6CB0 } else { 0x3B82C4 }, 1.0);
                p.stroke_poly(&body, true, if dark { 0x70B4F5 } else { 0x1E4E82 }, 1.0, 0.95);
                // 顶部金属滑盖
                p.fill_rect(4.5, 2.2, 6.2, 4.2, 0xE2E8F0, 1.0);
                p.fill_rect(8.2, 2.8, 1.5, 2.8, 0x3B82C4, 1.0);
                // 底部白色标签
                p.fill_rect(3.8, 8.6, 8.4, 5.2, if dark { 0xE2E8F0 } else { 0xFFFFFF }, 1.0);
                p.line(5.0, 10.6, 10.8, 10.6, 0x8BA0B8, 0.9, 0.85);
                p.line(5.0, 12.2, 9.8, 12.2, 0x8BA0B8, 0.9, 0.85);
            }
            IconKind::SaveAs => {
                let body = [(1.5, 1.8), (10.5, 1.8), (12.2, 3.5), (12.2, 12.8), (1.5, 12.8)];
                p.fill_poly(&body, if dark { 0x2B6CB0 } else { 0x3B82C4 }, 1.0);
                p.stroke_poly(&body, true, if dark { 0x70B4F5 } else { 0x1E4E82 }, 1.0, 0.95);
                p.fill_rect(3.6, 2.0, 5.5, 3.8, 0xE2E8F0, 1.0);
                p.fill_rect(6.8, 2.6, 1.3, 2.4, 0x3B82C4, 1.0);
                p.fill_rect(3.0, 7.6, 7.4, 4.8, 0xFFFFFF, 1.0);
                p.draw_pencil(8.0, 7.6);
            }
            IconKind::Undo => {
                let arrow = if dark { 0x58A6FF } else { 0x2B7DE9 };
                let edge = if dark { 0x93C5FD } else { 0x1B54A3 };
                p.fill_poly(&[(2.0, 6.8), (6.8, 2.8), (6.8, 5.2), (10.2, 5.2), (10.2, 8.2), (6.8, 8.2), (6.8, 10.6)], arrow, 1.0);
                p.fill_poly(&[(9.5, 5.2), (12.8, 5.8), (14.0, 8.2), (13.4, 11.4), (10.4, 13.0), (8.2, 13.0), (8.2, 10.6), (10.6, 10.6), (11.6, 9.2), (10.6, 8.0), (9.5, 8.0)], arrow, 1.0);
                p.stroke_poly(&[(2.0, 6.8), (6.8, 2.8), (6.8, 5.2), (10.4, 5.2), (13.0, 6.2), (14.0, 8.6), (13.2, 11.4), (10.6, 13.0), (8.2, 13.0), (8.2, 10.6), (10.4, 10.6), (11.5, 9.4), (10.4, 8.1), (6.8, 8.1), (6.8, 10.6)], true, edge, 0.9, 0.8);
            }
            IconKind::Redo => {
                let arrow = if dark { 0x58A6FF } else { 0x2B7DE9 };
                let edge = if dark { 0x93C5FD } else { 0x1B54A3 };
                p.fill_poly(&[(14.0, 6.8), (9.2, 2.8), (9.2, 5.2), (5.8, 5.2), (5.8, 8.2), (9.2, 8.2), (9.2, 10.6)], arrow, 1.0);
                p.fill_poly(&[(6.5, 5.2), (3.2, 5.8), (2.0, 8.2), (2.6, 11.4), (5.6, 13.0), (7.8, 13.0), (7.8, 10.6), (5.4, 10.6), (4.4, 9.2), (5.4, 8.0), (6.5, 8.0)], arrow, 1.0);
                p.stroke_poly(&[(14.0, 6.8), (9.2, 2.8), (9.2, 5.2), (5.6, 5.2), (3.0, 6.2), (2.0, 8.6), (2.8, 11.4), (5.4, 13.0), (7.8, 13.0), (7.8, 10.6), (5.6, 10.6), (4.5, 9.4), (5.6, 8.1), (9.2, 8.1), (9.2, 10.6)], true, edge, 0.9, 0.8);
            }
            IconKind::Cut => {
                // 金属刀刃
                p.line(5.8, 10.2, 11.2, 2.0, if dark { 0xCBD5E1 } else { 0x64748B }, 1.0, 1.6);
                p.line(10.2, 10.2, 4.8, 2.0, if dark { 0xE2E8F0 } else { 0x475569 }, 1.0, 1.6);
                // 铆钉
                p.fill_ellipse(8.0, 7.1, 1.0, 1.0, 0x94A3B8, 1.0);
                // 双色指环
                p.stroke_ellipse(4.7, 11.8, 2.2, 2.2, if dark { 0x60A5FA } else { 0x2563EB }, 1.0, 1.6);
                p.stroke_ellipse(11.3, 11.8, 2.2, 2.2, if dark { 0xF87171 } else { 0xDC2626 }, 1.0, 1.6);
            }
            IconKind::Copy => {
                p.draw_page(2.2, 1.6, 8.4, 10.4, dark);
                p.draw_page(5.4, 4.2, 8.4, 10.4, dark);
                p.line(7.1, 7.6, 12.1, 7.6, muted, 0.95, 0.9);
                p.line(7.1, 9.8, 12.1, 9.8, muted, 0.95, 0.9);
                p.line(7.1, 12.0, 10.8, 12.0, muted, 0.95, 0.9);
            }
            IconKind::Paste => {
                // 剪贴板
                p.fill_rrect(2.0, 2.8, 9.2, 11.4, 1.2, if dark { 0x9B6D3B } else { 0xC69353 }, 1.0);
                p.stroke_rrect(2.0, 2.8, 9.2, 11.4, 1.2, if dark { 0xD2A66E } else { 0x7C5321 }, 1.0, 0.95);
                // 顶部银夹
                p.fill_rrect(4.4, 1.5, 4.4, 2.6, 0.8, 0xCBD5E1, 1.0);
                p.stroke_rrect(4.4, 1.5, 4.4, 2.6, 0.8, 0x475569, 1.0, 0.9);
                // 纸页叠加
                p.draw_page(6.6, 5.4, 7.4, 9.0, dark);
                p.line(8.2, 8.5, 12.4, 8.5, muted, 0.9, 0.85);
                p.line(8.2, 10.6, 12.4, 10.6, muted, 0.9, 0.85);
                p.line(8.2, 12.5, 11.2, 12.5, muted, 0.9, 0.85);
            }
            IconKind::WordWrap => {
                p.line(2.0, 3.6, 14.0, 3.6, ink, 0.95, 1.4);
                p.line(2.0, 7.2, 11.2, 7.2, ink, 0.95, 1.4);
                p.line(2.0, 11.0, 6.4, 11.0, ink, 0.95, 1.4);
                let c = if dark { 0x58A6FF } else { 0x0078D4 };
                p.stroke_poly(&[(10.6, 7.2), (13.6, 7.2), (13.6, 11.2), (8.6, 11.2)], false, c, 1.0, 1.45);
                p.fill_poly(&[(7.6, 11.2), (10.3, 9.1), (10.3, 13.3)], c, 1.0);
            }
            IconKind::Comment => {
                p.line(2.0, 3.8, 14.0, 3.8, muted, 0.8, 1.1);
                p.line(2.0, 12.4, 11.5, 12.4, muted, 0.8, 1.1);
                let g = if dark { 0x4ADE80 } else { 0x1A7F37 };
                p.line(5.8, 11.2, 8.0, 5.0, g, 1.0, 1.8);
                p.line(9.2, 11.2, 11.4, 5.0, g, 1.0, 1.8);
            }
            IconKind::Find => {
                // 放大镜
                p.fill_ellipse(6.5, 6.5, 4.3, 4.3, if dark { 0x1E3A5F } else { 0xDCEEFF }, 0.95);
                p.stroke_ellipse(6.5, 6.5, 4.3, 4.3, if dark { 0x60A5FA } else { 0x2563EB }, 1.0, 1.5);
                p.line(4.5, 4.8, 5.8, 3.8, 0xFFFFFF, 0.75, 1.1);
                p.line(9.7, 9.7, 13.8, 13.8, if dark { 0xCBD5E1 } else { 0x475569 }, 1.0, 2.2);
            }
            IconKind::FindAll => {
                p.draw_page(1.8, 1.6, 9.6, 12.4, dark);
                p.fill_rect(3.4, 4.8, 6.2, 1.9, 0xFDE047, 0.95);
                p.fill_rect(3.4, 8.0, 5.2, 1.9, 0xFDE047, 0.95);
                p.fill_rect(3.4, 11.0, 4.2, 1.5, muted, 0.7);
                p.fill_ellipse(10.8, 10.6, 2.8, 2.8, if dark { 0x1E3A5F } else { 0xDCEEFF }, 1.0);
                p.stroke_ellipse(10.8, 10.6, 2.8, 2.8, if dark { 0x60A5FA } else { 0x2563EB }, 1.0, 1.25);
                p.line(12.9, 12.7, 14.8, 14.6, if dark { 0xCBD5E1 } else { 0x475569 }, 1.0, 1.7);
            }
            IconKind::Replace => {
                // 蓝橙替换方块 + 绿色双向箭头
                p.fill_rrect(1.5, 2.4, 6.0, 4.2, 0.8, if dark { 0x3B82F6 } else { 0x2563EB }, 1.0);
                p.fill_rrect(8.5, 9.4, 6.0, 4.2, 0.8, if dark { 0xF59E0B } else { 0xEA580C }, 1.0);
                p.line(2.8, 4.5, 6.2, 4.5, 0xFFFFFF, 0.95, 1.0);
                p.line(9.8, 11.5, 13.2, 11.5, 0xFFFFFF, 0.95, 1.0);
                let g = if dark { 0x4ADE80 } else { 0x16A34A };
                p.stroke_poly(&[(9.0, 4.2), (12.4, 4.2), (12.4, 7.6)], false, g, 1.0, 1.4);
                p.fill_poly(&[(12.4, 8.8), (10.5, 6.4), (14.3, 6.4)], g, 1.0);
                p.stroke_poly(&[(7.0, 11.8), (3.6, 11.8), (3.6, 8.4)], false, g, 1.0, 1.4);
                p.fill_poly(&[(3.6, 7.2), (1.7, 9.6), (5.5, 9.6)], g, 1.0);
            }
            IconKind::FindInFiles => {
                // 金黄文件夹 + 蓝放大镜
                p.fill_poly(
                    &[(1.5, 3.4), (5.8, 3.4), (7.0, 5.0), (13.0, 5.0), (13.0, 12.2), (1.5, 12.2)],
                    if dark { 0xC6973D } else { 0xF6CE68 },
                    1.0,
                );
                p.stroke_poly(
                    &[(1.5, 3.4), (5.8, 3.4), (7.0, 5.0), (13.0, 5.0), (13.0, 12.2), (1.5, 12.2)],
                    true,
                    if dark { 0xE7C572 } else { 0xB7861B },
                    1.0,
                    0.95,
                );
                p.fill_ellipse(10.6, 10.2, 3.0, 3.0, if dark { 0x1E3A5F } else { 0xDCEEFF }, 1.0);
                p.stroke_ellipse(10.6, 10.2, 3.0, 3.0, if dark { 0x60A5FA } else { 0x2563EB }, 1.0, 1.3);
                p.line(12.8, 12.4, 14.8, 14.4, if dark { 0xCBD5E1 } else { 0x334155 }, 1.0, 1.7);
            }
            IconKind::Hex => {
                // 0/1 二值矩阵框（纯几何清晰无模糊文字）
                let edge = if dark { 0x94A3B8 } else { 0x475569 };
                let bg = if dark { 0x1E293B } else { 0xF1F5F9 };
                p.fill_rrect(2.0, 2.0, 12.0, 12.0, 1.5, bg, 1.0);
                p.stroke_rrect(2.0, 2.0, 12.0, 12.0, 1.5, edge, 1.0, 1.05);
                // 0
                p.stroke_rrect(4.2, 4.0, 2.8, 3.4, 1.1, if dark { 0x60A5FA } else { 0x1D4ED8 }, 1.0, 1.1);
                // 1
                p.line(10.5, 4.0, 10.5, 7.4, if dark { 0xF472B6 } else { 0xBE123C }, 1.0, 1.35);
                // 1
                p.line(5.6, 8.8, 5.6, 12.2, if dark { 0xF472B6 } else { 0xBE123C }, 1.0, 1.35);
                // 0
                p.stroke_rrect(9.1, 8.8, 2.8, 3.4, 1.1, if dark { 0x60A5FA } else { 0x1D4ED8 }, 1.0, 1.1);
            }
            IconKind::MacroRec => {
                if active {
                    p.fill_ellipse(8.0, 8.0, 6.2, 6.2, 0xEF4444, 0.28);
                }
                p.stroke_ellipse(8.0, 8.0, 5.4, 5.4, if active { 0xDC2626 } else { ink }, 0.95, 1.3);
                p.fill_ellipse(8.0, 8.0, 3.2, 3.2, 0xE11D48, 1.0);
            }
            IconKind::MacroPlay => {
                let fill = if dark { 0x4ADE80 } else { 0x22C55E };
                let edge = if dark { 0x86EFAC } else { 0x15803D };
                p.fill_poly(&[(4.2, 2.8), (13.2, 8.0), (4.2, 13.2)], fill, 1.0);
                p.stroke_poly(&[(4.2, 2.8), (13.2, 8.0), (4.2, 13.2)], true, edge, 1.0, 1.0);
            }
            IconKind::MiniMap => {
                let edge = if dark { 0x94A3B8 } else { 0x64748B };
                let bg = if dark { 0x1E293B } else { 0xFFFFFF };
                p.fill_rrect(1.8, 2.2, 12.4, 11.6, 1.2, bg, 1.0);
                p.stroke_rrect(1.8, 2.2, 12.4, 11.6, 1.2, edge, 1.0, 1.0);
                p.fill_rect(10.0, 2.8, 3.6, 10.4, if dark { 0x264F78 } else { 0xDCEEFF }, 1.0);
                p.line(10.0, 2.2, 10.0, 13.8, edge, 0.9, 0.9);
                p.line(3.4, 5.0, 8.2, 5.0, muted, 0.9, 1.0);
                p.line(3.4, 7.6, 7.0, 7.6, muted, 0.9, 1.0);
                p.line(3.4, 10.2, 8.4, 10.2, muted, 0.9, 1.0);
                p.fill_rect(10.6, 4.2, 2.4, 3.2, if dark { 0x60A5FA } else { 0x2563EB }, 0.85);
            }
            IconKind::Ruler => {
                // 金黄列标尺
                p.fill_rrect(1.4, 4.6, 13.2, 6.8, 0.9, if dark { 0xD9A93B } else { 0xFCD34D }, 1.0);
                p.stroke_rrect(1.4, 4.6, 13.2, 6.8, 0.9, if dark { 0xFDE68A } else { 0xB45309 }, 1.0, 0.95);
                for (tx, th) in [(3.8, 3.6), (6.0, 2.1), (8.0, 3.6), (10.2, 2.1), (12.2, 3.6)] {
                    p.line(tx, 4.8, tx, 4.8 + th, 0x78350F, 1.0, 0.95);
                }
            }
            IconKind::SplitView => {
                let edge = if dark { 0x94A3B8 } else { 0x526071 };
                let bg = if dark { 0x1E293B } else { 0xFFFFFF };
                p.fill_rrect(1.8, 2.4, 12.4, 11.2, 1.2, bg, 1.0);
                p.fill_rect(1.8, 2.4, 12.4, 2.5, if dark { 0x3B82F6 } else { 0x4A90E2 }, 1.0);
                p.stroke_rrect(1.8, 2.4, 12.4, 11.2, 1.2, edge, 1.0, 1.0);
                p.line(8.0, 4.9, 8.0, 13.6, edge, 1.0, 1.1);
                p.line(3.3, 7.6, 6.6, 7.6, muted, 0.85, 0.9);
                p.line(3.3, 9.8, 6.0, 9.8, muted, 0.85, 0.9);
                p.line(9.5, 7.6, 12.8, 7.6, muted, 0.85, 0.9);
                p.line(9.5, 9.8, 12.2, 9.8, muted, 0.85, 0.9);
            }
            IconKind::ThemeDark => {
                // 精致弯月
                let moon_pts = [
                    (9.8, 2.2), (6.5, 3.0), (3.8, 5.4), (3.0, 8.8), (4.4, 12.2),
                    (7.8, 13.8), (11.4, 13.2), (13.4, 10.6), (10.2, 11.2), (7.5, 9.6),
                    (6.8, 6.4), (7.8, 3.6),
                ];
                p.fill_poly(&moon_pts, if dark { 0xFBBF24 } else { 0x475569 }, 1.0);
                p.stroke_poly(&moon_pts, true, if dark { 0xF59E0B } else { 0x1E293B }, 0.9, 0.85);
            }
            IconKind::Dock => {
                let edge = if dark { 0x94A3B8 } else { 0x526071 };
                let bg = if dark { 0x1E293B } else { 0xFFFFFF };
                p.fill_rrect(1.8, 2.4, 12.4, 11.2, 1.2, bg, 1.0);
                p.fill_rect(2.3, 2.9, 4.2, 10.2, if dark { 0x3B82F6 } else { 0x93C5FD }, 1.0);
                p.stroke_rrect(1.8, 2.4, 12.4, 11.2, 1.2, edge, 1.0, 1.0);
                p.line(6.5, 2.4, 6.5, 13.6, edge, 1.0, 1.0);
                p.line(8.2, 6.0, 12.4, 6.0, muted, 0.85, 0.95);
                p.line(8.2, 8.6, 11.8, 8.6, muted, 0.85, 0.95);
            }
            IconKind::Git => {
                // 珊瑚橙分支图
                let g = if dark { 0xFB923C } else { 0xE65100 };
                p.line(4.8, 4.5, 4.8, 11.5, g, 1.0, 1.5);
                p.stroke_poly(&[(4.8, 10.2), (10.8, 7.6), (10.8, 5.2)], false, g, 1.0, 1.4);
                p.fill_ellipse(4.8, 3.6, 1.8, 1.8, 0xFFFFFF, 1.0);
                p.stroke_ellipse(4.8, 3.6, 1.8, 1.8, g, 1.0, 1.35);
                p.fill_ellipse(4.8, 12.2, 1.8, 1.8, 0xFFFFFF, 1.0);
                p.stroke_ellipse(4.8, 12.2, 1.8, 1.8, g, 1.0, 1.35);
                p.fill_ellipse(10.8, 4.4, 1.8, 1.8, 0xFFFFFF, 1.0);
                p.stroke_ellipse(10.8, 4.4, 1.8, 1.8, g, 1.0, 1.35);
            }
            IconKind::WebPreview => {
                // 天蓝色地球仪
                p.fill_ellipse(8.0, 8.0, 5.8, 5.8, if dark { 0x1D4ED8 } else { 0x38BDF8 }, 1.0);
                p.stroke_ellipse(8.0, 8.0, 5.8, 5.8, if dark { 0x93C5FD } else { 0x0369A1 }, 1.0, 1.0);
                p.stroke_ellipse(8.0, 8.0, 2.8, 5.8, 0xE0F2FE, 0.9, 0.95);
                p.line(2.4, 6.2, 13.6, 6.2, 0xE0F2FE, 0.9, 0.9);
                p.line(2.4, 9.8, 13.6, 9.8, 0xE0F2FE, 0.9, 0.9);
            }
            IconKind::StartPage => {
                // 蓝色主页屋顶 + 房子
                let blue = if dark { 0x60A5FA } else { 0x2563EB };
                p.fill_poly(&[(1.8, 7.8), (8.0, 2.2), (14.2, 7.8)], blue, 1.0);
                p.fill_rect(3.6, 7.6, 8.8, 6.2, if dark { 0x334155 } else { 0xDCEEFF }, 1.0);
                p.stroke_rect(3.6, 7.6, 8.8, 6.2, blue, 1.0, 1.0);
                p.fill_rect(6.6, 9.8, 2.8, 4.0, blue, 1.0);
            }
            IconKind::MdLink => {
                let b = if dark { 0x60A5FA } else { 0x2563EB };
                p.stroke_rrect(2.0, 6.2, 6.0, 3.8, 1.9, b, 1.0, 1.35);
                p.stroke_rrect(8.0, 6.2, 6.0, 3.8, 1.9, b, 1.0, 1.35);
                p.line(6.2, 8.1, 9.8, 8.1, ink, 1.0, 1.4);
            }
            IconKind::MdImage => {
                let edge = if dark { 0x94A3B8 } else { 0x475569 };
                p.fill_rrect(1.8, 2.6, 12.4, 10.8, 1.2, if dark { 0x1E293B } else { 0xE0F2FE }, 1.0);
                p.stroke_rrect(1.8, 2.6, 12.4, 10.8, 1.2, edge, 1.0, 1.0);
                p.fill_ellipse(5.2, 5.8, 1.5, 1.5, 0xF59E0B, 1.0);
                p.fill_poly(&[(2.4, 12.8), (6.6, 7.8), (9.8, 11.2), (11.6, 9.2), (13.6, 12.8)], 0x16A34A, 1.0);
            }
            IconKind::MdHr => {
                p.line(2.0, 4.2, 14.0, 4.2, muted, 0.75, 1.1);
                p.line(2.0, 8.0, 14.0, 8.0, if dark { 0x60A5FA } else { 0x2563EB }, 1.0, 2.2);
                p.line(2.0, 11.8, 14.0, 11.8, muted, 0.75, 1.1);
            }
            IconKind::MdCode => {
                let c = if dark { 0xC084FC } else { 0x7C3AED };
                p.stroke_poly(&[(5.4, 4.2), (2.2, 8.0), (5.4, 11.8)], false, c, 1.0, 1.5);
                p.stroke_poly(&[(10.6, 4.2), (13.8, 8.0), (10.6, 11.8)], false, c, 1.0, 1.5);
                p.line(9.1, 3.6, 6.9, 12.4, if dark { 0x94A3B8 } else { 0x475569 }, 1.0, 1.3);
            }
            IconKind::MdUl => {
                let dot = if dark { 0x60A5FA } else { 0x2563EB };
                for y in [4.2, 8.0, 11.8] {
                    p.fill_ellipse(3.3, y, 1.3, 1.3, dot, 1.0);
                    p.line(6.4, y, 13.8, y, ink, 0.95, 1.35);
                }
            }
            IconKind::MdOl => {
                let num_c = if dark { 0x60A5FA } else { 0x2563EB };
                p.line(3.2, 3.0, 3.2, 5.4, num_c, 1.0, 1.3);
                p.line(2.3, 7.2, 4.2, 7.2, num_c, 1.0, 1.1);
                p.line(4.2, 7.2, 2.3, 9.2, num_c, 1.0, 1.1);
                p.line(2.3, 9.2, 4.2, 9.2, num_c, 1.0, 1.1);
                p.line(2.4, 11.2, 4.2, 11.2, num_c, 1.0, 1.1);
                p.line(2.4, 13.0, 4.2, 13.0, num_c, 1.0, 1.1);
                p.line(4.1, 11.2, 4.1, 13.0, num_c, 1.0, 1.1);
                for y in [4.2, 8.2, 12.0] {
                    p.line(6.4, y, 13.8, y, ink, 0.95, 1.35);
                }
            }
            IconKind::MdTask => {
                p.stroke_rrect(2.4, 3.2, 9.6, 9.6, 1.6, if dark { 0x94A3B8 } else { 0x475569 }, 1.0, 1.25);
            }
            IconKind::MdTaskDone => {
                p.fill_rrect(2.4, 3.2, 9.6, 9.6, 1.6, 0x16A34A, 1.0);
                p.stroke_poly(&[(4.5, 8.1), (6.7, 10.3), (10.2, 5.6)], false, 0xFFFFFF, 1.0, 1.6);
            }
            IconKind::MdQuote => {
                let b = if dark { 0x60A5FA } else { 0x1D4ED8 };
                p.fill_ellipse(5.0, 7.4, 2.3, 2.3, b, 1.0);
                p.stroke_poly(&[(7.0, 7.6), (6.4, 11.4), (4.6, 12.8)], false, b, 1.0, 1.5);
                p.fill_ellipse(11.0, 7.4, 2.3, 2.3, b, 1.0);
                p.stroke_poly(&[(13.0, 7.6), (12.4, 11.4), (10.6, 12.8)], false, b, 1.0, 1.5);
            }
            IconKind::MdTable => {
                let edge = if dark { 0x94A3B8 } else { 0x475569 };
                p.fill_rect(1.8, 2.6, 12.4, 10.8, if dark { 0x1E293B } else { 0xFFFFFF }, 1.0);
                p.fill_rect(1.8, 2.6, 12.4, 3.2, if dark { 0x2563EB } else { 0x3B82F6 }, 1.0);
                p.stroke_rect(1.8, 2.6, 12.4, 10.8, edge, 1.0, 1.0);
                p.line(1.8, 5.8, 14.2, 5.8, edge, 1.0, 0.9);
                p.line(1.8, 9.5, 14.2, 9.5, edge, 0.85, 0.9);
                p.line(6.0, 5.8, 6.0, 13.4, edge, 0.85, 0.9);
                p.line(10.2, 5.8, 10.2, 13.4, edge, 0.85, 0.9);
            }
            IconKind::MdFormatTable => {
                let edge = if dark { 0x94A3B8 } else { 0x475569 };
                p.fill_rect(1.8, 2.4, 11.0, 9.8, if dark { 0x1E293B } else { 0xFFFFFF }, 1.0);
                p.fill_rect(1.8, 2.4, 11.0, 2.8, if dark { 0x0EA5E9 } else { 0x0284C7 }, 1.0);
                p.stroke_rect(1.8, 2.4, 11.0, 9.8, edge, 1.0, 0.95);
                p.line(5.8, 5.2, 5.8, 12.2, edge, 0.85, 0.85);
                p.line(1.8, 8.6, 12.8, 8.6, edge, 0.85, 0.85);
                p.fill_ellipse(11.8, 11.4, 3.0, 3.0, 0x16A34A, 1.0);
                p.stroke_poly(&[(10.4, 11.5), (11.4, 12.5), (13.3, 10.2)], false, 0xFFFFFF, 1.0, 1.25);
            }
            IconKind::MdPreviewPane => {
                let edge = if dark { 0x94A3B8 } else { 0x475569 };
                p.fill_rrect(1.6, 2.4, 12.8, 11.2, 1.2, if dark { 0x1E293B } else { 0xFFFFFF }, 1.0);
                p.fill_rect(8.0, 2.8, 6.0, 10.4, if dark { 0x1E3A5F } else { 0xEFF6FF }, 1.0);
                p.stroke_rrect(1.6, 2.4, 12.8, 11.2, 1.2, edge, 1.0, 1.0);
                p.line(8.0, 2.4, 8.0, 13.6, edge, 1.0, 1.0);
                p.line(3.1, 5.6, 6.6, 5.6, muted, 0.9, 1.0);
                p.line(3.1, 8.2, 6.2, 8.2, muted, 0.9, 1.0);
                p.line(3.1, 10.8, 6.5, 10.8, muted, 0.9, 1.0);
                p.fill_ellipse(11.0, 8.0, 2.1, 1.5, if dark { 0x60A5FA } else { 0x2563EB }, 1.0);
                p.fill_ellipse(11.0, 8.0, 0.85, 0.85, 0xFFFFFF, 1.0);
            }
            IconKind::ExportHtml => {
                p.draw_page(2.0, 1.6, 10.0, 12.4, dark);
                p.fill_rect(3.4, 7.6, 10.8, 5.4, 0xEA580C, 1.0);
                p.line(5.2, 9.2, 5.2, 11.6, 0xFFFFFF, 1.0, 1.1);
                p.line(7.0, 9.2, 7.0, 11.6, 0xFFFFFF, 1.0, 1.1);
                p.line(5.2, 10.4, 7.0, 10.4, 0xFFFFFF, 1.0, 1.0);
                p.line(9.2, 9.2, 11.6, 9.2, 0xFFFFFF, 1.0, 1.1);
                p.line(10.4, 9.2, 10.4, 11.6, 0xFFFFFF, 1.0, 1.1);
            }
            IconKind::Settings => {
                let c = if dark { 0x94A3B8 } else { 0x475569 };
                for a in 0..8 {
                    let ang = a as f32 * std::f32::consts::FRAC_PI_4;
                    let x0 = 8.0 + ang.cos() * 4.2;
                    let y0 = 8.0 + ang.sin() * 4.2;
                    let x1 = 8.0 + ang.cos() * 6.2;
                    let y1 = 8.0 + ang.sin() * 6.2;
                    p.line(x0, y0, x1, y1, c, 1.0, 2.0);
                }
                p.fill_ellipse(8.0, 8.0, 4.4, 4.4, if dark { 0x64748B } else { 0x94A3B8 }, 1.0);
                p.stroke_ellipse(8.0, 8.0, 4.4, 4.4, c, 1.0, 1.0);
                p.fill_ellipse(8.0, 8.0, 2.0, 2.0, if dark { 0x1E293B } else { 0xFFFFFF }, 1.0);
            }
        }

        rt.SetAntialiasMode(prev_aa);
    }
}

pub fn draw_dropdown_caret(d2d: &ID2D1Factory, rt: &ID2D1RenderTarget, cx: f32, cy: f32, dark: bool) {
    let p = Pen { d2d, rt, ox: 0.0, oy: 0.0 };
    unsafe {
        p.fill_poly(
            &[(cx - 2.6, cy - 1.2), (cx + 2.6, cy - 1.2), (cx, cy + 2.0)],
            if dark { 0xCBD5E1 } else { 0x475569 },
            0.9,
        );
    }
}

pub fn draw_fold_chevron(
    d2d: &ID2D1Factory,
    rt: &ID2D1RenderTarget,
    cx: f32,
    cy: f32,
    collapsed: bool,
    dark: bool,
) {
    let p = Pen { d2d, rt, ox: 0.0, oy: 0.0 };
    let c = if dark { 0x8B949E } else { 0x6B7280 };
    unsafe {
        if collapsed {
            p.fill_poly(
                &[(cx - 2.2, cy - 3.4), (cx + 2.6, cy), (cx - 2.2, cy + 3.4)],
                c,
                0.9,
            );
        } else {
            p.fill_poly(
                &[(cx - 3.4, cy - 2.0), (cx + 3.4, cy - 2.0), (cx, cy + 2.6)],
                c,
                0.9,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_icons_are_distinct() {
        assert_eq!(ALL_ICONS.len(), 41);
        for (i, a) in ALL_ICONS.iter().enumerate() {
            for (j, b) in ALL_ICONS.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b);
                }
            }
        }
    }
}
