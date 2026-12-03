// EverEdit 主题（theme/*.ini）解析与应用
// 格式：[Theme] Key=#BG,#FG | [Style] Key=位掩码

use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default)]
pub struct Rgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgb {
    pub fn from_hex(s: &str) -> Option<Self> {
        let s = s.trim();
        if !s.starts_with('#') {
            return None;
        }
        let hex = &s[1..];
        let (r, g, b) = if hex.len() == 6 {
            (
                u8::from_str_radix(&hex[0..2], 16).ok()?,
                u8::from_str_radix(&hex[2..4], 16).ok()?,
                u8::from_str_radix(&hex[4..6], 16).ok()?,
            )
        } else if hex.len() == 3 {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (r, g, b)
        } else {
            return None;
        };
        Some(Rgb {
            r: r as f32 / 255.0,
            g: g as f32 / 255.0,
            b: b as f32 / 255.0,
            a: 1.0,
        })
    }

    pub fn luminance(self) -> f32 {
        0.2126 * self.r + 0.7152 * self.g + 0.0722 * self.b
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Self { a, ..self }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TokenStyle {
    pub fg: Option<Rgb>,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    pub bg: Rgb,
    pub fg: Rgb,
    pub gutter_bg: Rgb,
    pub gutter_fg: Rgb,
    pub active_line: Rgb,
    pub caret: Rgb,
    pub sel_bg: Rgb,
    pub sel_fg: Rgb,
    pub found: Rgb,
    pub guide: Rgb,
    pub chrome_bg: Rgb,
    pub chrome_border: Rgb,
    pub tab_active_bg: Rgb,
    pub tokens: [TokenStyle; 64],
}

impl Default for Theme {
    fn default() -> Self {
        let bg = Rgb::from_hex("#1e1e1e").unwrap();
        let fg = Rgb::from_hex("#d4d4d4").unwrap();
        Self {
            name: "Default".into(),
            dark: true,
            bg,
            fg,
            gutter_bg: bg,
            gutter_fg: Rgb::from_hex("#858585").unwrap(),
            active_line: Rgb::from_hex("#2a2a2a").unwrap(),
            caret: fg,
            sel_bg: Rgb::from_hex("#264f78").unwrap(),
            sel_fg: fg,
            found: Rgb::from_hex("#cd853f").unwrap(),
            guide: fg.with_alpha(0.08),
            chrome_bg: Rgb::from_hex("#252526").unwrap(),
            chrome_border: Rgb::from_hex("#38383a").unwrap(),
            tab_active_bg: bg,
            tokens: [TokenStyle::default(); 64],
        }
    }
}

pub fn parse_ini(text: &str) -> HashMap<String, HashMap<String, String>> {
    let mut out: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut section = "default".to_string();
    out.entry(section.clone()).or_default();
    let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    for raw in stripped.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') && line.len() >= 2 {
            section = line[1..line.len() - 1].trim().to_string();
            out.entry(section.clone()).or_default();
            continue;
        }
        if let Some(eq) = line.find('=') {
            if eq > 0 {
                let k = line[..eq].trim().to_lowercase();
                let v = line[eq + 1..].trim().to_string();
                out.entry(section.clone()).or_default().insert(k, v);
            }
        }
    }
    out
}

fn split_color(value: Option<&String>) -> (Option<Rgb>, Option<Rgb>) {
    let Some(v) = value else {
        return (None, None);
    };
    let parts: Vec<Option<Rgb>> = v.split(',').map(Rgb::from_hex).collect();
    if parts.len() >= 2 {
        (parts[0], parts[1])
    } else if parts.len() == 1 {
        (parts[0], parts[0])
    } else {
        (None, None)
    }
}

pub fn build_theme(name: &str, ini_text: &str, color_table: &HashMap<i32, String>) -> Theme {
    let ini = parse_ini(ini_text);
    let empty = HashMap::new();
    let theme_map = ini.get("Theme").or_else(|| ini.get("theme")).unwrap_or(&empty);
    let style_map = ini.get("Style").or_else(|| ini.get("style")).unwrap_or(&empty);

    let (d_bg, d_fg) = split_color(theme_map.get("default"));
    let bg = d_bg.unwrap_or_else(|| Rgb::from_hex("#1e1e1e").unwrap());
    let fg = d_fg.unwrap_or_else(|| Rgb::from_hex("#d4d4d4").unwrap());
    let dark = bg.luminance() < 0.5;

    let pick = |key: &str, want_bg: bool, fallback: Rgb| -> Rgb {
        let (c_bg, c_fg) = split_color(theme_map.get(&key.to_lowercase()));
        (if want_bg { c_bg } else { c_fg }).unwrap_or(fallback)
    };

    let caret_raw = pick("Caret", false, fg);
    let caret = if (caret_raw.luminance() - bg.luminance()).abs() > 0.25 {
        caret_raw
    } else {
        fg
    };

    let mut tokens = [TokenStyle::default(); 64];
    for (&idx, cname) in color_table {
        if !(0..64).contains(&idx) {
            continue;
        }
        let key = cname.to_lowercase();
        let (_, t_fg) = split_color(theme_map.get(&key));
        let bits = style_map
            .get(&key)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        tokens[idx as usize] = TokenStyle {
            fg: t_fg,
            bold: (bits & 1) != 0,
            italic: (bits & 2) != 0,
            underline: (bits & 4) != 0,
        };
    }

    let chrome_bg = if dark {
        Rgb::from_hex("#252526").unwrap()
    } else {
        Rgb::from_hex("#f3f3f3").unwrap()
    };
    let chrome_border = if dark {
        Rgb::from_hex("#3c3c3c").unwrap()
    } else {
        Rgb::from_hex("#d4d4d4").unwrap()
    };

    let sel_bg_raw = pick(
        "Selection",
        true,
        Rgb::from_hex(if dark { "#264f78" } else { "#b8d8ff" }).unwrap(),
    );
    // 浅色主题下若主题里的 Selection 背景太暗，会导致深色/彩色语法文字看不清，自动调亮为柔和浅蓝
    let sel_bg = if !dark && sel_bg_raw.luminance() < 0.65 {
        Rgb::from_hex("#b8d8ff").unwrap()
    } else if dark && sel_bg_raw.luminance() > 0.55 {
        Rgb::from_hex("#264f78").unwrap()
    } else {
        sel_bg_raw
    };

    Theme {
        name: name.to_string(),
        dark,
        bg,
        fg,
        gutter_bg: pick("LineNumber", true, bg),
        gutter_fg: pick(
            "LineNumber",
            false,
            Rgb::from_hex(if dark { "#858585" } else { "#888888" }).unwrap(),
        ),
        active_line: pick(
            "ActiveLine",
            true,
            Rgb::from_hex(if dark { "#2a2a2a" } else { "#f2f2f2" }).unwrap(),
        ),
        caret,
        sel_bg,
        sel_fg: pick("Selection", false, fg),
        found: pick("Found", true, Rgb::from_hex("#cd853f").unwrap()),
        guide: if dark {
            Rgb { r: 1.0, g: 1.0, b: 1.0, a: 0.08 }
        } else {
            Rgb { r: 0.0, g: 0.0, b: 0.0, a: 0.08 }
        },
        chrome_bg,
        chrome_border,
        tab_active_bg: bg,
        tokens,
    }
}
