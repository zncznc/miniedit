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
    pub bg: Option<Rgb>,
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
    pub ruler_bg: Rgb,
    pub ruler_fg: Rgb,
    pub url_fg: Rgb,
    pub bookmark_fg: Rgb,
    pub highlights: [(Rgb, Rgb); 8],
    pub tokens: [TokenStyle; 64],
}

fn default_highlights(dark: bool) -> [(Rgb, Rgb); 8] {
    if dark {
        [
            (Rgb::from_hex("#7A2E2E").unwrap(), Rgb::from_hex("#FFD9D9").unwrap()),
            (Rgb::from_hex("#7A4A1E").unwrap(), Rgb::from_hex("#FFE6C7").unwrap()),
            (Rgb::from_hex("#6E6420").unwrap(), Rgb::from_hex("#FFF6C2").unwrap()),
            (Rgb::from_hex("#2E5E36").unwrap(), Rgb::from_hex("#D6F5DA").unwrap()),
            (Rgb::from_hex("#27496D").unwrap(), Rgb::from_hex("#D6E7FA").unwrap()),
            (Rgb::from_hex("#3F3470").unwrap(), Rgb::from_hex("#E3DAFB").unwrap()),
            (Rgb::from_hex("#1F5A57").unwrap(), Rgb::from_hex("#CFF3EF").unwrap()),
            (Rgb::from_hex("#4A4A52").unwrap(), Rgb::from_hex("#E8EAED").unwrap()),
        ]
    } else {
        [
            (Rgb::from_hex("#FFD6D6").unwrap(), Rgb::from_hex("#5A1A1A").unwrap()),
            (Rgb::from_hex("#FFE6BF").unwrap(), Rgb::from_hex("#5A3400").unwrap()),
            (Rgb::from_hex("#FFF5B8").unwrap(), Rgb::from_hex("#4A3F00").unwrap()),
            (Rgb::from_hex("#D6F5D6").unwrap(), Rgb::from_hex("#124D12").unwrap()),
            (Rgb::from_hex("#CFE8FF").unwrap(), Rgb::from_hex("#0D3B66").unwrap()),
            (Rgb::from_hex("#E8DAFF").unwrap(), Rgb::from_hex("#3B1E78").unwrap()),
            (Rgb::from_hex("#CCF2F0").unwrap(), Rgb::from_hex("#0E4A47").unwrap()),
            (Rgb::from_hex("#E4E6EB").unwrap(), Rgb::from_hex("#2C2F36").unwrap()),
        ]
    }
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
            ruler_bg: Rgb::from_hex("#24262b").unwrap(),
            ruler_fg: Rgb::from_hex("#8890a0").unwrap(),
            url_fg: Rgb::from_hex("#56b6c2").unwrap(),
            bookmark_fg: Rgb::from_hex("#3b8ff5").unwrap(),
            highlights: default_highlights(true),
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
        let (t_bg, t_fg) = split_color(theme_map.get(&key));
        let distinct_bg = t_bg.filter(|c| {
            (c.r - bg.r).abs() + (c.g - bg.g).abs() + (c.b - bg.b).abs() > 0.03
        });
        let bits = style_map
            .get(&key)
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0);
        tokens[idx as usize] = TokenStyle {
            bg: distinct_bg,
            fg: t_fg,
            bold: (bits & 1) != 0,
            italic: (bits & 2) != 0,
            underline: (bits & 4) != 0 || (bits & 16) != 0,
        };
    }

    let chrome_bg = if dark {
        Rgb::from_hex("#252526").unwrap()
    } else {
        Rgb::from_hex("#eceff4").unwrap()
    };
    let chrome_border = if dark {
        Rgb::from_hex("#3c3c3c").unwrap()
    } else {
        Rgb::from_hex("#d5dae2").unwrap()
    };

    let sel_bg = pick(
        "Selection",
        true,
        Rgb::from_hex(if dark { "#264f78" } else { "#000080" }).unwrap(),
    );
    let sel_fg_raw = pick("Selection", false, Rgb::from_hex("#ffffff").unwrap());
    let sel_fg = if (sel_bg.luminance() - sel_fg_raw.luminance()).abs() < 0.25 {
        Rgb::from_hex(if sel_bg.luminance() < 0.5 { "#ffffff" } else { "#000000" }).unwrap()
    } else {
        sel_fg_raw
    };

    let def_hl = default_highlights(dark);
    let mut highlights = def_hl;
    for i in 0..8 {
        let key = format!("highlight{}", i + 1);
        let (hb, hf) = split_color(theme_map.get(&key));
        highlights[i] = (hb.unwrap_or(def_hl[i].0), hf.unwrap_or(def_hl[i].1));
    }
    let ruler_bg = Rgb::from_hex(if dark { "#24262b" } else { "#f7f8fa" }).unwrap();
    let ruler_fg = Rgb::from_hex(if dark { "#7b8494" } else { "#8a93a2" }).unwrap();
    let url_fg = pick(
        "Url",
        false,
        Rgb::from_hex(if dark { "#56b6c2" } else { "#0969da" }).unwrap(),
    );
    let bookmark_fg = pick("BookMark", false, Rgb::from_hex("#3b8ff5").unwrap());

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
        sel_fg,
        found: pick("Found", true, Rgb::from_hex("#cd853f").unwrap()),
        guide: if dark {
            Rgb { r: 1.0, g: 1.0, b: 1.0, a: 0.08 }
        } else {
            Rgb { r: 0.0, g: 0.0, b: 0.0, a: 0.08 }
        },
        chrome_bg,
        chrome_border,
        tab_active_bg: bg,
        ruler_bg,
        ruler_fg,
        url_fg,
        bookmark_fg,
        highlights,
        tokens,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_bg_and_underline_parsed() {
        let ini = r#"
[Theme]
Default=#FFFFFF,#000000
Selection=#000080,#FFFFFF
Highlight2=#FF8040,#FFFFFF
Comment1=#FFFFFF,#008000
Url=#FFFFFF,#008080
[Style]
Url=16
Comment1=1
"#;
        let mut table = HashMap::new();
        table.insert(1, "Comment1".to_string());
        table.insert(7, "Url".to_string());
        table.insert(21, "Highlight2".to_string());
        let th = build_theme("Test", ini, &table);
        let hl2 = th.tokens[21];
        assert!(hl2.bg.is_some(), "Highlight2 should preserve distinct bg");
        let bg = hl2.bg.unwrap();
        assert!((bg.r - 1.0).abs() < 0.02 && (bg.g - 0.502).abs() < 0.02 && (bg.b - 0.251).abs() < 0.02);
        let fg = hl2.fg.unwrap();
        assert!((fg.r - 1.0).abs() < 0.02 && (fg.g - 1.0).abs() < 0.02 && (fg.b - 1.0).abs() < 0.02);
        assert!(th.tokens[1].bg.is_none(), "Same-as-default bg should collapse to None");
        assert!(th.tokens[1].bold);
        assert!(th.tokens[7].underline);
        // 浅色主题保留主题原始深蓝选区背景与纯白前景色
        assert!(th.sel_bg.r < 0.05 && th.sel_bg.g < 0.05 && th.sel_bg.b > 0.45);
        assert!(th.sel_fg.r > 0.95 && th.sel_fg.g > 0.95 && th.sel_fg.b > 0.95);
    }
}
