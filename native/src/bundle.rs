// 加载 assets/reference 下的 EverEdit 语法、主题与设置

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::mac::{interpret, InterpretResult};
use crate::theme::{build_theme, Theme};

pub fn read_text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_default();
    if bytes.len() > 1 && bytes[0] == 0xff && bytes[1] == 0xfe {
        return crate::text::decode_as(&bytes, "utf-16le");
    }
    if bytes.len() > 1 && bytes[0] == 0xfe && bytes[1] == 0xff {
        return crate::text::decode_as(&bytes, "utf-16be");
    }
    match String::from_utf8(bytes.clone()) {
        Ok(text) => text,
        Err(_) => {
            let (text, _, _) = encoding_rs::GBK.decode(&bytes);
            text.into_owned()
        }
    }
}

fn list_ext(dir: &Path, ext: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.to_lowercase().ends_with(ext))
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

pub fn ref_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("MINIEDIT_ROOT") {
        let p = PathBuf::from(dir).join("assets").join("reference");
        if p.exists() {
            return p;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let p1 = dir.join("web").join("assets").join("reference");
            if p1.exists() {
                return p1;
            }
            let p2 = dir.join("assets").join("reference");
            if p2.exists() {
                return p2;
            }
        }
    }
    PathBuf::from("assets").join("reference")
}

pub struct ReferenceBundle {
    pub syntax_names: Vec<String>,
    pub theme_names: Vec<String>,
    pub syntax_files: HashMap<String, String>,
    pub theme_files: HashMap<String, String>,
    pub color_table: HashMap<i32, String>,
}

impl ReferenceBundle {
    pub fn load(dir: &Path) -> Self {
        let syn_dir = dir.join("syntax");
        let theme_dir = dir.join("theme");
        let syntax_names = list_ext(&syn_dir, ".mac");
        let theme_names = list_ext(&theme_dir, ".ini");

        let mut syntax_files = HashMap::new();
        for name in &syntax_names {
            syntax_files.insert(name.clone(), read_text(&syn_dir.join(name)));
        }
        for name in list_ext(&syn_dir, ".kwd") {
            syntax_files.insert(name.clone(), read_text(&syn_dir.join(name)));
        }

        let mut theme_files = HashMap::new();
        for name in &theme_names {
            theme_files.insert(name.clone(), read_text(&theme_dir.join(name)));
        }

        let color_table = syntax_files
            .get("const.mac")
            .map(|src| interpret(src, &syntax_files, "const.mac").color_table)
            .unwrap_or_default();

        Self {
            syntax_names,
            theme_names,
            syntax_files,
            theme_files,
            color_table,
        }
    }

    pub fn load_syntax(&self, name: &str) -> InterpretResult {
        let src = self.syntax_files.get(name).map(|s| s.as_str()).unwrap_or("");
        interpret(src, &self.syntax_files, name)
    }

    pub fn load_theme(&self, name: &str) -> Theme {
        let ini = self.theme_files.get(name).map(|s| s.as_str()).unwrap_or("");
        build_theme(name, ini, &self.color_table)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::highlight::compile;

    #[test]
    fn verify_all_syntaxes_and_themes() {
        let dir = Path::new("..").join("assets").join("reference");
        let bundle = ReferenceBundle::load(&dir);
        assert!(bundle.syntax_names.len() >= 67);
        assert!(bundle.theme_names.len() >= 24);
        let mut total_errors = 0usize;
        let mut checked = 0usize;
        for name in &bundle.syntax_names {
            let src = bundle.syntax_files.get(name).map(|s| s.as_str()).unwrap_or("");
            if !src.to_ascii_lowercase().contains("createparser") {
                continue;
            }
            checked += 1;
            let res = bundle.load_syntax(name);
            if !res.errors.is_empty() {
                eprintln!("SYNTAX ERROR in {}: {:?}", name, res.errors);
            }
            total_errors += res.errors.len();
            let _compiled = compile(&res.root);
        }
        assert!(checked >= 60, "至少应检查 60+ 主语法文件，实际 {}", checked);
        assert_eq!(total_errors, 0, "mac 解释器不应出现未支持语句错误");
        for tname in &bundle.theme_names {
            let t = bundle.load_theme(tname);
            assert!(!t.name.is_empty());
        }
    }
}
