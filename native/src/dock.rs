// 停靠侧栏数据模型：文件树、大纲符号提取、文件夹内递归查找

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockTab {
    Files,
    OpenTabs,
    Outline,
    Bookmarks,
    Snippets,
    Favorites,
    Git,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BottomTab {
    Search,
    Output,
}

fn is_ignored_dir(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".svn"
            | ".hg"
            | "node_modules"
            | "__pycache__"
            | ".venv"
            | "venv"
            | "target"
            | "dist"
            | "build"
            | "out"
            | ".next"
            | ".cache"
            | ".idea"
            | ".vscode"
            | "obj"
            | "vendor"
    )
}

fn is_binary_ext(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "exe"
                    | "dll"
                    | "pdb"
                    | "png"
                    | "jpg"
                    | "jpeg"
                    | "gif"
                    | "ico"
                    | "zip"
                    | "7z"
                    | "pdf"
                    | "obj"
                    | "lib"
                    | "so"
                    | "woff2"
                    | "mp3"
                    | "mp4"
            )
        })
        .unwrap_or(false)
}

#[derive(Clone, Debug)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub depth: usize,
    pub expanded: bool,
}

#[derive(Clone, Debug)]
pub struct OutlineItem {
    pub line: usize,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct SearchHit {
    pub path: Option<String>,
    pub file_name: String,
    pub line: usize,
    pub preview: String,
}

pub fn build_tree(root: &Path, expanded_dirs: &HashSet<PathBuf>) -> Vec<TreeEntry> {
    fn walk(dir: &Path, depth: usize, expanded_dirs: &HashSet<PathBuf>, out: &mut Vec<TreeEntry>) {
        if depth > 6 || out.len() > 800 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for entry in rd.flatten() {
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') && name != ".gitignore" {
                continue;
            }
            if is_ignored_dir(&name) {
                continue;
            }
            if p.is_dir() {
                dirs.push((name, p));
            } else {
                files.push((name, p));
            }
        }
        dirs.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
        files.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));

        for (name, p) in dirs {
            let exp = expanded_dirs.contains(&p);
            out.push(TreeEntry {
                path: p.clone(),
                name,
                is_dir: true,
                depth,
                expanded: exp,
            });
            if exp {
                walk(&p, depth + 1, expanded_dirs, out);
            }
        }
        for (name, p) in files {
            out.push(TreeEntry {
                path: p,
                name,
                is_dir: false,
                depth,
                expanded: false,
            });
        }
    }

    let mut out = Vec::new();
    walk(root, 0, expanded_dirs, &mut out);
    out
}

pub fn extract_outline(lines: &[String]) -> Vec<OutlineItem> {
    let mut out = Vec::new();
    let prefixes = [
        "fn ", "pub fn ", "async fn ", "struct ", "pub struct ", "enum ", "impl ",
        "def ", "class ", "function ", "async function ", "export function ", "export class ",
        "func ", "sub ", "Sub ", "Function ", "# ", "## ", "### ",
    ];
    for (idx, raw) in lines.iter().enumerate() {
        let t = raw.trim();
        if t.is_empty() {
            continue;
        }
        if prefixes.iter().any(|p| t.starts_with(p)) {
            let label: String = t.chars().take(48).collect();
            out.push(OutlineItem { line: idx, label });
        }
    }
    out
}

pub fn find_in_folder(dir: &Path, query: &str, case_sensitive: bool, max_hits: usize) -> Vec<SearchHit> {
    let mut hits = Vec::new();
    if query.is_empty() {
        return hits;
    }
    let q_lower = query.to_lowercase();

    fn walk(
        dir: &Path,
        query: &str,
        q_lower: &str,
        case_sensitive: bool,
        max_hits: usize,
        hits: &mut Vec<SearchHit>,
        depth: usize,
    ) {
        if depth > 6 || hits.len() >= max_hits {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            if hits.len() >= max_hits {
                break;
            }
            let p = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_ignored_dir(&name) {
                continue;
            }
            if p.is_dir() {
                walk(&p, query, q_lower, case_sensitive, max_hits, hits, depth + 1);
                continue;
            }
            if is_binary_ext(&p) {
                continue;
            }
            let Ok(meta) = fs::metadata(&p) else {
                continue;
            };
            if meta.len() > 2 * 1024 * 1024 {
                continue;
            }
            let Ok(bytes) = fs::read(&p) else {
                continue;
            };
            let det = text::detect(&bytes);
            if det.binary {
                continue;
            }
            for (li, line) in det.text.lines().enumerate() {
                let matched = if case_sensitive {
                    line.contains(query)
                } else {
                    line.to_lowercase().contains(q_lower)
                };
                if matched {
                    hits.push(SearchHit {
                        path: Some(p.to_string_lossy().into_owned()),
                        file_name: name.clone(),
                        line: li,
                        preview: line.trim().chars().take(90).collect(),
                    });
                    if hits.len() >= max_hits {
                        break;
                    }
                }
            }
        }
    }

    walk(dir, query, &q_lower, case_sensitive, max_hits, &mut hits, 0);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_and_search() {
        let lines = vec![
            "# Title".into(),
            "fn alpha() {".into(),
            "  let x = 1;".into(),
            "}".into(),
            "class Beta:".into(),
        ];
        let items = extract_outline(&lines);
        assert_eq!(items.len(), 3);
        assert_eq!(items[1].line, 1);

        let hits = find_in_folder(Path::new("src"), "extract_outline", true, 20);
        assert!(!hits.is_empty());
    }
}
