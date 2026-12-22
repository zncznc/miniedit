// 完整搜索引擎：普通/区分大小写/全字匹配/正则表达式/扩展转义(\n,\t,\r,\\,\0)/前后循环查找/
// 全部高亮/捕获组替换/跨文件查找与批量替换（含 .bak 备份、反向匹配、排除目录、仅路径）

use fancy_regex::Regex;
use std::path::{Path, PathBuf};

use crate::dock::SearchHit;
use crate::text;

#[derive(Clone, Debug)]
pub struct SearchOptions {
    pub query: String,
    pub replace: String,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub extended: bool,
    pub wrap_around: bool,
    pub continue_next_file: bool,
    pub close_on_find: bool,
    pub highlight_all: bool,
    pub incremental: bool,
}

impl Default for SearchOptions {
    fn default() -> Self {
        Self {
            query: String::new(),
            replace: String::new(),
            case_sensitive: false,
            whole_word: false,
            regex: false,
            extended: false,
            wrap_around: true,
            continue_next_file: false,
            close_on_find: false,
            highlight_all: true,
            incremental: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct FilesSearchOptions {
    pub dir: PathBuf,
    pub file_filter: String,
    pub exclude_dirs: String,
    pub include_subdirs: bool,
    pub invert_match: bool,
    pub files_only: bool,
    pub backup_on_replace: bool,
}

impl Default for FilesSearchOptions {
    fn default() -> Self {
        Self {
            dir: PathBuf::new(),
            file_filter: "*.*".to_string(),
            exclude_dirs: ".git;target;node_modules;dist;build".to_string(),
            include_subdirs: true,
            invert_match: false,
            files_only: false,
            backup_on_replace: false,
        }
    }
}

pub fn decode_extended(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() {
            match chars[i + 1] {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '0' => out.push('\0'),
                '\\' => out.push('\\'),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            }
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn escape_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for ch in s.chars() {
        if "\\.^$|?*+()[]{}".contains(ch) {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

pub fn build_regex(opts: &SearchOptions) -> Result<Regex, String> {
    if opts.query.is_empty() {
        return Err("查找内容为空".to_string());
    }
    let raw = if opts.regex {
        opts.query.clone()
    } else {
        let q = if opts.extended {
            decode_extended(&opts.query)
        } else {
            opts.query.clone()
        };
        escape_literal(&q)
    };
    let bounded = if opts.whole_word {
        format!(r"\b(?:{})\b", raw)
    } else {
        raw
    };
    let pattern = if opts.case_sensitive {
        bounded
    } else {
        format!("(?i){}", bounded)
    };
    Regex::new(&pattern).map_err(|e| format!("无效的查找表达式：{}", e))
}

fn expand_replacement(raw_repl: &str, caps: &fancy_regex::Captures<'_>, opts: &SearchOptions) -> String {
    let repl = if opts.extended || opts.regex {
        decode_extended(raw_repl)
    } else {
        raw_repl.to_string()
    };
    if !opts.regex {
        return repl;
    }
    let mut out = String::with_capacity(repl.len());
    let chars: Vec<char> = repl.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if (chars[i] == '$' || chars[i] == '\\') && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
            let idx = (chars[i + 1] as u8 - b'0') as usize;
            if let Some(m) = caps.get(idx) {
                out.push_str(m.as_str());
            }
            i += 2;
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

fn byte_offsets_to_line_col(line_starts: &[usize], text: &str, byte_pos: usize) -> (usize, usize) {
    let pos = byte_pos.min(text.len());
    let line = match line_starts.binary_search(&pos) {
        Ok(i) => i,
        Err(i) => i.saturating_sub(1),
    };
    let col = text[line_starts[line]..pos].chars().count();
    (line, col)
}

/// 返回所有单行命中 `(line, start_char_col, end_char_col)`
pub fn find_all_in_lines(lines: &[String], opts: &SearchOptions) -> Result<Vec<(usize, usize, usize)>, String> {
    if opts.query.is_empty() {
        return Ok(Vec::new());
    }
    let re = build_regex(opts)?;
    let mut out = Vec::new();
    let multiline = opts.regex || (opts.extended && opts.query.contains("\\n"));
    if multiline {
        let text = lines.join("\n");
        let mut line_starts = Vec::with_capacity(lines.len());
        let mut acc = 0usize;
        for (idx, l) in lines.iter().enumerate() {
            line_starts.push(acc);
            acc += l.len() + if idx + 1 < lines.len() { 1 } else { 0 };
        }
        let mut pos = 0usize;
        while pos <= text.len() {
            let Ok(Some(m)) = re.find_from_pos(&text, pos) else {
                break;
            };
            let (sl, sc) = byte_offsets_to_line_col(&line_starts, &text, m.start());
            let (el, ec) = byte_offsets_to_line_col(&line_starts, &text, m.end());
            if sl == el {
                out.push((sl, sc, ec));
            } else {
                out.push((sl, sc, lines[sl].chars().count()));
            }
            pos = if m.end() > m.start() {
                m.end()
            } else {
                match text[m.start()..].chars().next() {
                    Some(ch) => m.start() + ch.len_utf8(),
                    None => break,
                }
            };
            if out.len() >= 10000 {
                break;
            }
        }
    } else {
        for (li, line) in lines.iter().enumerate() {
            let mut pos = 0usize;
            while pos <= line.len() {
                let Ok(Some(m)) = re.find_from_pos(line, pos) else {
                    break;
                };
                if m.end() == m.start() {
                    pos = match line[m.start()..].chars().next() {
                        Some(ch) => m.start() + ch.len_utf8(),
                        None => break,
                    };
                    continue;
                }
                let sc = line[..m.start()].chars().count();
                let ec = line[..m.end()].chars().count();
                out.push((li, sc, ec));
                pos = m.end();
                if out.len() >= 10000 {
                    return Ok(out);
                }
            }
        }
    }
    Ok(out)
}

pub fn find_next_pos(
    lines: &[String],
    from_line: usize,
    from_col: usize,
    backward: bool,
    opts: &SearchOptions,
) -> Result<Option<(usize, usize, usize)>, String> {
    let hits = find_all_in_lines(lines, opts)?;
    if hits.is_empty() {
        return Ok(None);
    }
    if backward {
        if let Some(h) = hits
            .iter()
            .rev()
            .find(|(l, sc, _)| *l < from_line || (*l == from_line && *sc < from_col))
        {
            return Ok(Some(*h));
        }
        if opts.wrap_around {
            return Ok(hits.last().copied());
        }
        Ok(None)
    } else {
        if let Some(h) = hits
            .iter()
            .find(|(l, sc, _)| *l > from_line || (*l == from_line && *sc >= from_col))
        {
            return Ok(Some(*h));
        }
        if opts.wrap_around {
            return Ok(hits.first().copied());
        }
        Ok(None)
    }
}

pub fn replace_all_in_text(text: &str, opts: &SearchOptions) -> Result<(String, usize), String> {
    if opts.query.is_empty() {
        return Ok((text.to_string(), 0));
    }
    let re = build_regex(opts)?;
    let mut out = String::with_capacity(text.len());
    let mut last = 0usize;
    let mut count = 0usize;
    while last <= text.len() {
        let Ok(Some(caps)) = re.captures_from_pos(text, last) else {
            break;
        };
        let Some(m0) = caps.get(0) else {
            break;
        };
        if m0.end() == m0.start() {
            if let Some(ch) = text[m0.start()..].chars().next() {
                out.push_str(&text[last..m0.start() + ch.len_utf8()]);
                last = m0.start() + ch.len_utf8();
                continue;
            }
            break;
        }
        out.push_str(&text[last..m0.start()]);
        out.push_str(&expand_replacement(&opts.replace, &caps, opts));
        last = m0.end();
        count += 1;
    }
    out.push_str(&text[last..]);
    Ok((out, count))
}

fn match_wildcard(name: &str, pattern: &str) -> bool {
    let p = pattern.trim().to_lowercase();
    if p.is_empty() || p == "*" || p == "*.*" {
        return true;
    }
    let n = name.to_lowercase();
    if let Some(ext) = p.strip_prefix("*.") {
        return n.ends_with(&format!(".{}", ext));
    }
    n.contains(&p.replace('*', ""))
}

fn file_matches_filter(path: &Path, filter: &str) -> bool {
    let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let parts: Vec<&str> = filter.split(|c| c == ';' || c == ',' || c == ' ').filter(|s| !s.trim().is_empty()).collect();
    if parts.is_empty() {
        return true;
    }
    parts.iter().any(|p| match_wildcard(&name, p))
}

fn dir_excluded(name: &str, exclude: &str) -> bool {
    let nl = name.to_lowercase();
    exclude
        .split(|c| c == ';' || c == ',' || c == ' ')
        .filter(|s| !s.trim().is_empty())
        .any(|e| nl == e.trim().to_lowercase())
}

fn collect_files(dir: &Path, fopts: &FilesSearchOptions, out: &mut Vec<PathBuf>) {
    if out.len() >= 5000 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        let name = ent.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            if fopts.include_subdirs && !dir_excluded(&name, &fopts.exclude_dirs) {
                collect_files(&p, fopts, out);
            }
        } else if p.is_file() && file_matches_filter(&p, &fopts.file_filter) {
            out.push(p);
            if out.len() >= 5000 {
                return;
            }
        }
    }
}

pub fn search_in_files(fopts: &FilesSearchOptions, sopts: &SearchOptions) -> Result<Vec<SearchHit>, String> {
    let re = build_regex(sopts)?;
    let mut files = Vec::new();
    collect_files(&fopts.dir, fopts, &mut files);
    let mut hits = Vec::new();
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.len() > 8 * 1024 * 1024 {
            continue;
        }
        let det = text::detect(&bytes);
        if det.binary {
            continue;
        }
        let content = text::decode_as(&bytes, det.encoding);
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.to_string_lossy().into_owned());
        let mut matched_file = false;
        for (li, line) in content.lines().enumerate() {
            let is_match = re.is_match(line).unwrap_or(false);
            if is_match != fopts.invert_match {
                if fopts.files_only {
                    hits.push(SearchHit {
                        file_name: file_name.clone(),
                        path: Some(path.to_string_lossy().into_owned()),
                        line: li,
                        preview: path.to_string_lossy().into_owned(),
                    });
                    matched_file = true;
                    break;
                }
                let prev: String = line.trim().chars().take(120).collect();
                hits.push(SearchHit {
                    file_name: file_name.clone(),
                    path: Some(path.to_string_lossy().into_owned()),
                    line: li,
                    preview: prev,
                });
                if hits.len() >= 2000 {
                    return Ok(hits);
                }
            }
        }
        let _ = matched_file;
    }
    Ok(hits)
}

pub fn replace_in_files(fopts: &FilesSearchOptions, sopts: &SearchOptions) -> Result<(usize, usize), String> {
    let _ = build_regex(sopts)?;
    let mut files = Vec::new();
    collect_files(&fopts.dir, fopts, &mut files);
    let mut modified_files = 0usize;
    let mut total_replacements = 0usize;
    for path in files {
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        if bytes.len() > 8 * 1024 * 1024 {
            continue;
        }
        let det = text::detect(&bytes);
        if det.binary {
            continue;
        }
        let content = text::decode_as(&bytes, det.encoding);
        let (updated, count) = replace_all_in_text(&content, sopts)?;
        if count > 0 {
            if fopts.backup_on_replace {
                let bak = PathBuf::from(format!("{}.bak", path.to_string_lossy()));
                let _ = std::fs::write(&bak, &bytes);
            }
            let encoded = text::encode(&updated, det.encoding);
            if std::fs::write(&path, encoded).is_ok() {
                modified_files += 1;
                total_replacements += count;
            }
        }
    }
    Ok((modified_files, total_replacements))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_modes_and_replace_work() {
        let lines = vec![
            "REA is here and real REA.".to_string(),
            "rea lowercase".to_string(),
            "line1\tcol2".to_string(),
        ];

        // 全字 + 区分大小写
        let opts = SearchOptions {
            query: "REA".into(),
            case_sensitive: true,
            whole_word: true,
            ..Default::default()
        };
        let hits = find_all_in_lines(&lines, &opts).unwrap();
        assert_eq!(hits, vec![(0, 0, 3), (0, 21, 24)]);

        // 前后循环查找
        assert_eq!(find_next_pos(&lines, 0, 22, false, &opts).unwrap(), Some((0, 0, 3)));
        assert_eq!(find_next_pos(&lines, 0, 0, true, &opts).unwrap(), Some((0, 21, 24)));

        // 扩展转义 \t
        let ext = SearchOptions {
            query: r"line1\tcol2".into(),
            extended: true,
            ..Default::default()
        };
        assert_eq!(find_all_in_lines(&lines, &ext).unwrap(), vec![(2, 0, 10)]);

        // 正则捕获组替换
        let rx = SearchOptions {
            query: r"(\w+)=(\d+)".into(),
            replace: r"$1:[$2]".into(),
            regex: true,
            ..Default::default()
        };
        let (out, cnt) = replace_all_in_text("a=10, b=20", &rx).unwrap();
        assert_eq!(cnt, 2);
        assert_eq!(out, "a:[10], b:[20]");
    }

    #[test]
    fn files_search_and_replace_with_backup() {
        let dir = PathBuf::from(r"D:\.temp\miniedit_search_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f1 = dir.join("a.txt");
        let f2 = dir.join("skip.bin.md");
        std::fs::write(&f1, "hello foo\nworld bar\n").unwrap();
        std::fs::write(&f2, "hello foo\n").unwrap();

        let fopts = FilesSearchOptions {
            dir: dir.clone(),
            file_filter: "*.txt".into(),
            backup_on_replace: true,
            ..Default::default()
        };
        let sopts = SearchOptions {
            query: "foo".into(),
            replace: "baz".into(),
            ..Default::default()
        };
        let hits = search_in_files(&fopts, &sopts).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].file_name, "a.txt");

        let inv = FilesSearchOptions { invert_match: true, ..fopts.clone() };
        let inv_hits = search_in_files(&inv, &sopts).unwrap();
        assert_eq!(inv_hits.len(), 1);
        assert!(inv_hits[0].preview.contains("world bar"));

        let (mf, rc) = replace_in_files(&fopts, &sopts).unwrap();
        assert_eq!((mf, rc), (1, 1));
        assert!(std::fs::read_to_string(&f1).unwrap().contains("hello baz"));
        assert!(PathBuf::from(format!("{}.bak", f1.to_string_lossy())).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
