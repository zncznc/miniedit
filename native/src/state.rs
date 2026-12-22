// 状态文件：%APPDATA%/MiniEdit/state.json —— 与 Electron 版共用同一份，卸载重装不丢设置。

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct WindowState {
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub x: Option<f64>,
    pub y: Option<f64>,
    #[serde(default)]
    pub maximized: bool,
}

fn default_true() -> bool {
    true
}

fn default_tab_size() -> usize {
    4
}

fn default_line_spacing() -> u32 {
    155
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct State {
    #[serde(default)]
    pub theme: String,
    #[serde(default)]
    pub dark_theme: String,
    #[serde(default)]
    pub light_theme: String,
    #[serde(default = "default_true")]
    pub grayscale_aa: bool,
    #[serde(default = "default_true")]
    pub show_toolbar: bool,
    #[serde(default = "default_true")]
    pub show_tabbar: bool,
    #[serde(default = "default_true")]
    pub show_statusbar: bool,
    #[serde(default)]
    pub show_ruler: bool,
    #[serde(default)]
    pub show_minimap: bool,
    #[serde(default = "default_true")]
    pub auto_pair: bool,
    #[serde(default = "default_true")]
    pub hide_single_tab: bool,
    #[serde(default = "default_tab_size")]
    pub tab_size: usize,
    #[serde(default = "default_line_spacing")]
    pub line_spacing_pct: u32,
    #[serde(default)]
    pub ui_layout_version: u32,
    #[serde(default)]
    pub favorites: Vec<String>,
    #[serde(default)]
    pub window: Option<WindowState>,
    #[serde(default)]
    pub recent: Vec<String>,
    #[serde(default)]
    pub last_dir: String,
    #[serde(default)]
    pub zoom: i32,
}

impl Default for State {
    fn default() -> Self {
        State {
            theme: String::new(),
            dark_theme: String::new(),
            light_theme: String::new(),
            grayscale_aa: true,
            show_toolbar: true,
            show_tabbar: true,
            show_statusbar: true,
            show_ruler: false,
            show_minimap: false,
            auto_pair: true,
            hide_single_tab: true,
            tab_size: 4,
            line_spacing_pct: 155,
            ui_layout_version: 2,
            favorites: Vec::new(),
            window: None,
            recent: Vec::new(),
            last_dir: String::new(),
            zoom: 0,
        }
    }
}

pub fn user_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("MINIEDIT_USERDATA") {
        return PathBuf::from(dir);
    }
    let base = std::env::var("APPDATA").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(base).join("MiniEdit")
}

impl State {
    fn file() -> PathBuf {
        user_data_dir().join("state.json")
    }

    pub fn load() -> State {
        let text = std::fs::read_to_string(Self::file()).unwrap_or_default();
        if text.trim().is_empty() {
            return State::default();
        }
        // cjs 版写的是 lastDir / window.width，这里用 serde 的别名接住
        #[derive(Deserialize)]
        #[serde(rename_all = "camelCase")]
        struct Raw {
            #[serde(default)]
            theme: String,
            #[serde(default)]
            dark_theme: String,
            #[serde(default)]
            light_theme: String,
            #[serde(default = "default_true")]
            grayscale_aa: bool,
            #[serde(default = "default_true")]
            show_toolbar: bool,
            #[serde(default = "default_true")]
            show_tabbar: bool,
            #[serde(default = "default_true")]
            show_statusbar: bool,
            #[serde(default)]
            show_ruler: bool,
            #[serde(default)]
            show_minimap: bool,
            #[serde(default = "default_true")]
            auto_pair: bool,
            #[serde(default = "default_true")]
            hide_single_tab: bool,
            #[serde(default = "default_tab_size")]
            tab_size: usize,
            #[serde(default = "default_line_spacing")]
            line_spacing_pct: u32,
            #[serde(default)]
            ui_layout_version: u32,
            #[serde(default)]
            favorites: Vec<String>,
            #[serde(default)]
            window: Option<WindowState>,
            #[serde(default)]
            recent: Vec<String>,
            #[serde(default, rename = "lastDir")]
            last_dir: String,
            #[serde(default)]
            zoom: i32,
        }
        match serde_json::from_str::<Raw>(&text) {
            Ok(raw) => {
                let mut st = State {
                    theme: raw.theme,
                    dark_theme: raw.dark_theme,
                    light_theme: raw.light_theme,
                    grayscale_aa: raw.grayscale_aa,
                    show_toolbar: raw.show_toolbar,
                    show_tabbar: raw.show_tabbar,
                    show_statusbar: raw.show_statusbar,
                    show_ruler: raw.show_ruler,
                    show_minimap: raw.show_minimap,
                    auto_pair: raw.auto_pair,
                    hide_single_tab: raw.hide_single_tab,
                    tab_size: raw.tab_size.clamp(2, 8),
                    line_spacing_pct: raw.line_spacing_pct.clamp(125, 200),
                    ui_layout_version: raw.ui_layout_version,
                    favorites: raw.favorites,
                    window: raw.window,
                    recent: raw.recent,
                    last_dir: raw.last_dir,
                    zoom: raw.zoom,
                };
                // 从 2.2.0 升级到 2.2.1：默认清爽布局、鲜明高亮与清晰字号
                if st.ui_layout_version < 2 {
                    st.show_ruler = false;
                    st.show_minimap = false;
                    st.hide_single_tab = true;
                    st.line_spacing_pct = 155;
                    if st.zoom < -1 {
                        st.zoom = 0;
                    }
                    if st.theme.is_empty() || st.theme.eq_ignore_ascii_case("Markdown.ini") {
                        st.theme = "EverEdit.ini".to_string();
                    }
                    st.ui_layout_version = 2;
                    st.save();
                }
                st
            }
            Err(_) => State::default(),
        }
    }

    pub fn save(&self) {
        let dir = user_data_dir();
        let _ = std::fs::create_dir_all(&dir);
        let payload = serde_json::json!({
            "theme": self.theme,
            "darkTheme": self.dark_theme,
            "lightTheme": self.light_theme,
            "grayscaleAa": self.grayscale_aa,
            "showToolbar": self.show_toolbar,
            "showTabbar": self.show_tabbar,
            "showStatusbar": self.show_statusbar,
            "showRuler": self.show_ruler,
            "showMinimap": self.show_minimap,
            "autoPair": self.auto_pair,
            "hideSingleTab": self.hide_single_tab,
            "tabSize": self.tab_size,
            "lineSpacingPct": self.line_spacing_pct,
            "uiLayoutVersion": self.ui_layout_version,
            "favorites": self.favorites,
            "window": self.window,
            "recent": self.recent,
            "lastDir": self.last_dir,
            "zoom": self.zoom,
        });
        if let Ok(text) = serde_json::to_string_pretty(&payload) {
            let _ = std::fs::write(dir.join("state.json"), text);
        }
    }

    pub fn add_recent(&mut self, path: &str) {
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_string());
        self.recent.truncate(16);
        if let Some(parent) = std::path::Path::new(path).parent() {
            self.last_dir = parent.to_string_lossy().into_owned();
        }
        self.save();
    }

    pub fn toggle_favorite(&mut self, path: &str) -> bool {
        if let Some(pos) = self.favorites.iter().position(|p| p == path) {
            self.favorites.remove(pos);
            self.save();
            false
        } else {
            self.favorites.push(path.to_string());
            self.save();
            true
        }
    }
}
