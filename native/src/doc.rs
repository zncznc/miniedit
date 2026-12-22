// 原生文档模型与文本编辑内核（多标签、光标/选区、撤销/重做、高亮与折叠缓存）

use std::collections::HashSet;
use std::path::Path;

use fancy_regex::Regex;

use crate::bundle::ReferenceBundle;
use crate::fold::{fold_regions, visible_rows, FoldMeta, FoldRegion};
use crate::highlight::{compile, highlight_lines, CompiledRegion, Span};
use crate::tools;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize, // 字符列（非字节偏移）
}

#[derive(Clone, Debug)]
struct UndoSnap {
    lines: Vec<String>,
    anchor: Pos,
    caret: Pos,
}

pub struct Document {
    pub title: String,
    pub path: Option<String>,
    pub encoding: String,
    pub eol: String,
    pub syntax_name: String,
    pub dirty: bool,
    pub read_only: bool,
    pub hex_mode: bool,
    pub overwrite_mode: bool,
    pub reading_mode: bool,
    pub raw_bytes: Vec<u8>,
    pub lines: Vec<String>,
    pub line_state: Vec<u8>,
    pub user_markers: Vec<(String, usize)>,
    pub anchor: Pos,
    pub caret: Pos,
    pub extra_carets: Vec<Pos>,
    pub scroll_y: f32,
    pub split_scroll_y: f32,
    pub scroll_x: f32,
    pub spans: Vec<Vec<Span>>,
    pub fold_list: Vec<FoldRegion>,
    pub collapsed: HashSet<usize>,
    pub bookmarks: HashSet<usize>,
    pub comment_line: String,
    pub comment_block: (String, String),
    pub pairs: String,
    undo: Vec<UndoSnap>,
    redo: Vec<UndoSnap>,
    last_edit_ms: u64,
    compiled: Option<CompiledRegion>,
    fold_metas: Vec<FoldMeta>,
}

fn char_to_byte(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |(idx, _)| idx)
}

fn char_len(s: &str) -> usize {
    s.chars().count()
}

pub fn syntax_for_ext(ext: &str) -> &'static str {
    match ext.to_ascii_lowercase().as_str() {
        "rs" => "rust.mac",
        "js" | "mjs" | "cjs" => "js.mac",
        "ts" | "tsx" => "typescript.mac",
        "py" | "pyw" => "python.mac",
        "c" | "h" => "c.mac",
        "cpp" | "cc" | "cxx" | "hpp" => "cpp.mac",
        "cs" => "csharp.mac",
        "java" => "java.mac",
        "go" => "go.mac",
        "html" | "htm" => "html.mac",
        "css" => "css.mac",
        "xml" | "svg" | "csproj" => "xml.mac",
        "json" => "json.mac",
        "md" | "markdown" => "markdown.mac",
        "sql" => "sql.mac",
        "php" => "php.mac",
        "rb" => "ruby.mac",
        "lua" => "lua.mac",
        "sh" | "bash" => "bash.mac",
        "bat" | "cmd" => "bat.mac",
        "ps1" => "powershell.mac",
        "ini" | "cfg" | "conf" => "ini.mac",
        "yaml" | "yml" => "yaml.mac",
        "toml" => "ini.mac",
        "mac" => "vbscript.mac",
        "nsi" | "nsh" => "nsis.mac",
        _ => "txt.mac",
    }
}

pub fn default_ext_for_syntax(syntax_name: &str) -> &'static str {
    match syntax_name {
        "rust.mac" => "rs",
        "js.mac" => "js",
        "typescript.mac" => "ts",
        "python.mac" => "py",
        "c.mac" => "c",
        "cpp.mac" => "cpp",
        "csharp.mac" => "cs",
        "java.mac" => "java",
        "go.mac" => "go",
        "html.mac" => "html",
        "css.mac" => "css",
        "xml.mac" => "xml",
        "json.mac" => "json",
        "markdown.mac" => "md",
        "sql.mac" => "sql",
        "php.mac" => "php",
        "ruby.mac" => "rb",
        "lua.mac" => "lua",
        "bash.mac" => "sh",
        "bat.mac" => "bat",
        "powershell.mac" => "ps1",
        "ini.mac" => "ini",
        "yaml.mac" => "yaml",
        "nsis.mac" => "nsi",
        _ => "txt",
    }
}

pub fn save_filters_for_syntax(syntax_name: &str) -> Vec<(&'static str, &'static [&'static str])> {
    const TABLE: &[(&str, &[&str], &[&str])] = &[
        ("文本文档 (*.txt)", &["txt"], &["txt.mac"]),
        ("Markdown (*.md)", &["md", "markdown"], &["markdown.mac"]),
        ("Python (*.py)", &["py", "pyw"], &["python.mac"]),
        (
            "JavaScript / TypeScript (*.js;*.ts)",
            &["js", "mjs", "cjs", "ts", "tsx", "jsx"],
            &["js.mac", "typescript.mac"],
        ),
        (
            "C / C++ (*.c;*.cpp;*.h)",
            &["c", "h", "cpp", "hpp", "cc", "cxx"],
            &["c.mac", "cpp.mac"],
        ),
        ("Rust (*.rs)", &["rs"], &["rust.mac"]),
        ("Go (*.go)", &["go"], &["go.mac"]),
        ("Java (*.java)", &["java"], &["java.mac"]),
        ("C# (*.cs)", &["cs"], &["csharp.mac"]),
        ("HTML / CSS (*.html;*.css)", &["html", "htm", "css"], &["html.mac", "css.mac"]),
        ("JSON (*.json)", &["json"], &["json.mac"]),
        (
            "YAML / XML / INI / TOML",
            &["yaml", "yml", "xml", "ini", "cfg", "conf", "toml"],
            &["yaml.mac", "xml.mac", "ini.mac"],
        ),
        (
            "Shell / Batch / PowerShell",
            &["sh", "bash", "bat", "cmd", "ps1"],
            &["bash.mac", "bat.mac", "powershell.mac"],
        ),
        ("SQL (*.sql)", &["sql"], &["sql.mac"]),
        ("PHP / Ruby / Lua", &["php", "rb", "lua"], &["php.mac", "ruby.mac", "lua.mac"]),
    ];
    let mut out = Vec::with_capacity(TABLE.len() + 1);
    if let Some(&(label, exts, _)) = TABLE.iter().find(|(_, _, syns)| syns.contains(&syntax_name)) {
        out.push((label, exts));
    }
    for &(label, exts, syns) in TABLE {
        if !syns.contains(&syntax_name) {
            out.push((label, exts));
        }
    }
    out.push(("所有文件 (*.*)", &["*"]));
    out
}

impl Document {
    pub fn new_empty(title: &str) -> Self {
        Self {
            title: title.into(),
            path: None,
            encoding: "utf-8".into(),
            eol: "CRLF".into(),
            syntax_name: "txt.mac".into(),
            dirty: false,
            read_only: false,
            hex_mode: false,
            overwrite_mode: false,
            reading_mode: false,
            raw_bytes: Vec::new(),
            lines: vec![String::new()],
            line_state: vec![0],
            user_markers: Vec::new(),
            anchor: Pos { line: 0, col: 0 },
            caret: Pos { line: 0, col: 0 },
            extra_carets: Vec::new(),
            scroll_y: 0.0,
            split_scroll_y: 0.0,
            scroll_x: 0.0,
            spans: vec![Vec::new()],
            fold_list: Vec::new(),
            collapsed: HashSet::new(),
            bookmarks: HashSet::new(),
            comment_line: String::new(),
            comment_block: (String::new(), String::new()),
            pairs: "()[]{}\"\"''".into(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit_ms: 0,
            compiled: None,
            fold_metas: Vec::new(),
        }
    }

    pub fn from_text(
        title: &str,
        path: Option<String>,
        text: &str,
        encoding: &str,
        eol: &str,
        bundle: &ReferenceBundle,
    ) -> Self {
        let norm = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut lines: Vec<String> = norm.split('\n').map(|s| s.to_string()).collect();
        if lines.is_empty() {
            lines.push(String::new());
        }
        let ext = path
            .as_deref()
            .and_then(|p| Path::new(p).extension())
            .and_then(|e| e.to_str())
            .unwrap_or("");
        let syn = syntax_for_ext(ext);
        let syn_name = if bundle.syntax_files.contains_key(syn) {
            syn.to_string()
        } else {
            "txt.mac".to_string()
        };
        let mut doc = Self {
            title: title.into(),
            path,
            encoding: encoding.into(),
            eol: eol.into(),
            syntax_name: syn_name,
            dirty: false,
            read_only: false,
            hex_mode: false,
            overwrite_mode: false,
            reading_mode: false,
            raw_bytes: Vec::new(),
            line_state: vec![0; lines.len()],
            user_markers: Vec::new(),
            lines,
            anchor: Pos { line: 0, col: 0 },
            caret: Pos { line: 0, col: 0 },
            extra_carets: Vec::new(),
            scroll_y: 0.0,
            split_scroll_y: 0.0,
            scroll_x: 0.0,
            spans: Vec::new(),
            fold_list: Vec::new(),
            collapsed: HashSet::new(),
            bookmarks: HashSet::new(),
            comment_line: String::new(),
            comment_block: (String::new(), String::new()),
            pairs: "()[]{}\"\"''".into(),
            undo: Vec::new(),
            redo: Vec::new(),
            last_edit_ms: 0,
            compiled: None,
            fold_metas: Vec::new(),
        };
        doc.apply_syntax(&doc.syntax_name.clone(), bundle);
        doc
    }

    pub fn apply_syntax(&mut self, syntax_name: &str, bundle: &ReferenceBundle) {
        self.syntax_name = syntax_name.to_string();
        if bundle.syntax_files.contains_key(syntax_name) {
            let res = bundle.load_syntax(syntax_name);
            self.comment_line = res.root.meta.get("commentLine").cloned().unwrap_or_default();
            let bs = res.root.meta.get("commentBlockStart").cloned().unwrap_or_default();
            let be = res.root.meta.get("commentBlockEnd").cloned().unwrap_or_default();
            self.comment_block = (bs, be);
            if let Some(p) = res.root.meta.get("pairs") {
                if !p.is_empty() {
                    self.pairs = p.clone();
                }
            }
            self.fold_metas = res.root.collect_fold_metas();
            self.compiled = Some(compile(&res.root));
        } else {
            self.comment_line.clear();
            self.comment_block = (String::new(), String::new());
            self.fold_metas.clear();
            self.compiled = None;
        }
        self.recompute_decorations();
    }

    pub fn recompute_decorations(&mut self) {
        self.sync_line_state_len();
        self.spans = if let Some(ref compiled) = self.compiled {
            highlight_lines(&self.lines, compiled, 4000)
        } else {
            vec![Vec::new(); self.lines.len()]
        };
        self.fold_list = fold_regions(&self.lines, &self.fold_metas, 4);
    }

    pub fn sync_line_state_len(&mut self) {
        self.line_state.resize(self.lines.len(), 0);
    }

    pub fn mark_line_dirty(&mut self, line: usize) {
        self.sync_line_state_len();
        if line < self.line_state.len() {
            self.line_state[line] = 1;
        }
    }

    pub fn mark_saved_lines(&mut self) {
        self.sync_line_state_len();
        for st in &mut self.line_state {
            if *st == 1 {
                *st = 2;
            }
        }
    }

    pub fn set_user_marker(&mut self, word: &str, color_idx: usize) {
        let w = word.trim();
        if w.is_empty() {
            return;
        }
        self.user_markers.retain(|(existing, _)| existing != w);
        self.user_markers.push((w.to_string(), color_idx.min(7)));
    }

    pub fn clear_user_markers(&mut self) {
        self.user_markers.clear();
    }

    pub fn select_current_line(&mut self) {
        let l = self.caret.line.min(self.lines.len().saturating_sub(1));
        self.anchor = Pos { line: l, col: 0 };
        self.caret = Pos { line: l, col: self.lines[l].chars().count() };
    }

    pub fn delete_word_at_caret(&mut self, now: u64) {
        if let Some((s, e, _)) = self.word_at(self.caret) {
            self.anchor = s;
            self.caret = e;
            self.insert_str("", now, true);
        }
    }

    pub fn delete_word_left(&mut self, now: u64) {
        let l = self.caret.line;
        let chars: Vec<char> = self.lines[l].chars().collect();
        let mut s = self.caret.col.min(chars.len());
        while s > 0 && chars[s - 1].is_whitespace() {
            s -= 1;
        }
        while s > 0 && (chars[s - 1].is_alphanumeric() || chars[s - 1] == '_') {
            s -= 1;
        }
        if s == self.caret.col && s > 0 {
            s -= 1;
        }
        self.anchor = Pos { line: l, col: s };
        self.insert_str("", now, true);
    }

    pub fn delete_word_right(&mut self, now: u64) {
        let l = self.caret.line;
        let chars: Vec<char> = self.lines[l].chars().collect();
        let mut e = self.caret.col.min(chars.len());
        while e < chars.len() && chars[e].is_whitespace() {
            e += 1;
        }
        while e < chars.len() && (chars[e].is_alphanumeric() || chars[e] == '_') {
            e += 1;
        }
        if e == self.caret.col && e < chars.len() {
            e += 1;
        }
        self.anchor = self.caret;
        self.caret = Pos { line: l, col: e };
        self.insert_str("", now, true);
    }

    pub fn duplicate_selection_or_line(&mut self, now: u64) {
        if self.has_selection() {
            let sel = self.selected_text();
            let (_, e) = self.selection_range();
            self.anchor = e;
            self.caret = e;
            self.insert_str(&sel, now, true);
        } else {
            self.duplicate_line(now);
        }
    }

    pub fn copy_or_cut_bookmarked_lines(&mut self, cut: bool, now: u64) -> String {
        let mut idxs: Vec<usize> = self.bookmarks.iter().copied().filter(|&i| i < self.lines.len()).collect();
        idxs.sort_unstable();
        if idxs.is_empty() {
            return String::new();
        }
        let collected: Vec<String> = idxs.iter().map(|&i| self.lines[i].clone()).collect();
        if cut {
            let keep: Vec<String> = self
                .lines
                .iter()
                .enumerate()
                .filter(|(i, _)| !self.bookmarks.contains(i))
                .map(|(_, l)| l.clone())
                .collect();
            let next_text = if keep.is_empty() { String::new() } else { keep.join("\n") };
            self.bookmarks.clear();
            self.select_all();
            self.insert_str(&next_text, now, true);
        }
        collected.join("\n")
    }

    pub fn paste_indented(&mut self, text: &str, now: u64) {
        let l = self.caret.line.min(self.lines.len().saturating_sub(1));
        let indent: String = self.lines[l].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let norm = text.replace("\r\n", "\n").replace('\r', "\n");
        let parts: Vec<&str> = norm.split('\n').collect();
        let mut out = String::new();
        for (i, p) in parts.iter().enumerate() {
            if i == 0 {
                out.push_str(p);
            } else {
                out.push('\n');
                if !p.is_empty() {
                    out.push_str(&indent);
                }
                out.push_str(p);
            }
        }
        self.insert_str(&out, now, true);
    }

    pub fn pos_to_offset(&self, pos: Pos) -> usize {
        let eol_len = if self.eol == "CRLF" { 2 } else { 1 };
        let mut acc = 0usize;
        let line_lim = pos.line.min(self.lines.len().saturating_sub(1));
        for i in 0..line_lim {
            acc += self.lines[i].len() + eol_len;
        }
        let col_bytes: usize = self.lines[line_lim].chars().take(pos.col).map(|c| c.len_utf8()).sum();
        acc + col_bytes
    }

    pub fn offset_to_pos(&self, byte_offset: usize) -> Pos {
        let eol_len = if self.eol == "CRLF" { 2 } else { 1 };
        let mut acc = 0usize;
        for (i, line) in self.lines.iter().enumerate() {
            if byte_offset <= acc + line.len() {
                let rel = byte_offset - acc;
                let mut b = 0usize;
                let mut c = 0usize;
                for ch in line.chars() {
                    if b + ch.len_utf8() > rel {
                        break;
                    }
                    b += ch.len_utf8();
                    c += 1;
                }
                return Pos { line: i, col: c };
            }
            acc += line.len() + eol_len;
        }
        let last = self.lines.len().saturating_sub(1);
        Pos { line: last, col: self.lines[last].chars().count() }
    }

    pub fn insert_char_with_autopair(&mut self, ch: &str, auto_pair: bool, now_ms: u64) {
        if self.read_only || !auto_pair || self.has_selection() || ch.chars().count() != 1 {
            self.insert_str(ch, now_ms, false);
            return;
        }
        let c = ch.chars().next().unwrap();
        let line = &self.lines[self.caret.line];
        let next_ch = line.chars().nth(self.caret.col);
        if matches!(c, ')' | ']' | '}' | '"' | '\'') && next_ch == Some(c) {
            self.caret.col += 1;
            self.anchor = self.caret;
            return;
        }
        let pair = match c {
            '(' => Some("()"),
            '[' => Some("[]"),
            '{' => Some("{}"),
            '"' => Some("\"\""),
            '\'' => Some("''"),
            _ => None,
        };
        if let Some(both) = pair {
            self.insert_str(both, now_ms, false);
            if self.caret.col > 0 {
                self.caret.col -= 1;
                self.anchor = self.caret;
            }
        } else {
            self.insert_str(ch, now_ms, false);
        }
    }

    pub fn collect_completions(&self, prefix: &str, extra_words: &[String]) -> Vec<String> {
        let pl = prefix.to_lowercase();
        if pl.is_empty() {
            return Vec::new();
        }
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        for line in self.lines.iter().take(2000) {
            let mut cur = String::new();
            for ch in line.chars() {
                if is_w(ch) {
                    cur.push(ch);
                } else if !cur.is_empty() {
                    if cur.len() > prefix.len()
                        && cur.to_lowercase().starts_with(&pl)
                        && seen.insert(cur.clone())
                    {
                        out.push(cur.clone());
                    }
                    cur.clear();
                }
            }
            if !cur.is_empty()
                && cur.len() > prefix.len()
                && cur.to_lowercase().starts_with(&pl)
                && seen.insert(cur.clone())
            {
                out.push(cur);
            }
            if out.len() >= 24 {
                break;
            }
        }
        for w in extra_words {
            if w.len() > prefix.len() && w.to_lowercase().starts_with(&pl) && seen.insert(w.clone()) {
                out.push(w.clone());
            }
        }
        out.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        out.truncate(12);
        out
    }

    pub fn find_url_spans(line: &str) -> Vec<(usize, usize, String)> {
        let mut out = Vec::new();
        let mut offset = 0usize;
        while offset < line.len() {
            let rest = &line[offset..];
            let next = ["https://", "http://", "mailto:"]
                .iter()
                .filter_map(|p| rest.find(p).map(|i| offset + i))
                .min();
            let Some(start) = next else {
                break;
            };
            let after = &line[start..];
            let end_rel = after
                .find(|c: char| {
                    c.is_whitespace()
                        || matches!(c, '"' | '\'' | '<' | '>' | ')' | ']' | '}' | ',' | ';')
                })
                .unwrap_or(after.len());
            let end = start + end_rel;
            let url = &line[start..end];
            if url.len() >= 10 {
                out.push((start, end, url.to_string()));
            }
            offset = end.max(start + 1);
        }
        out
    }

    pub fn url_at(&self, pos: Pos) -> Option<String> {
        let line = self.lines.get(pos.line)?;
        let byte = char_to_byte(line, pos.col);
        Self::find_url_spans(line)
            .into_iter()
            .find(|(s, e, _)| byte >= *s && byte <= *e)
            .map(|(_, _, u)| u)
    }

    pub fn visible_rows(&self) -> Vec<usize> {
        visible_rows(self.lines.len(), &self.fold_list, &self.collapsed).rows
    }

    pub fn full_text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn selection_range(&self) -> (Pos, Pos) {
        if self.anchor <= self.caret {
            (self.anchor, self.caret)
        } else {
            (self.caret, self.anchor)
        }
    }

    pub fn has_selection(&self) -> bool {
        self.anchor != self.caret
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn pos_in_selection(&self, pos: Pos) -> bool {
        if !self.has_selection() {
            return false;
        }
        let (s, e) = self.selection_range();
        pos >= s && pos <= e
    }

    pub fn selection_stats(&self) -> Option<(usize, usize)> {
        if !self.has_selection() {
            return None;
        }
        let (s, e) = self.selection_range();
        let chars = self.selected_text().chars().count();
        let lines = e.line.saturating_sub(s.line) + 1;
        Some((chars, lines))
    }

    fn push_undo(&mut self, now_ms: u64, force: bool) {
        if !force && now_ms.saturating_sub(self.last_edit_ms) < 600 && !self.undo.is_empty() {
            self.last_edit_ms = now_ms;
            return;
        }
        self.last_edit_ms = now_ms;
        self.undo.push(UndoSnap {
            lines: self.lines.clone(),
            anchor: self.anchor,
            caret: self.caret,
        });
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self) -> bool {
        let Some(snap) = self.undo.pop() else {
            return false;
        };
        self.redo.push(UndoSnap {
            lines: self.lines.clone(),
            anchor: self.anchor,
            caret: self.caret,
        });
        self.lines = snap.lines;
        self.anchor = snap.anchor;
        self.caret = snap.caret;
        self.dirty = true;
        self.recompute_decorations();
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(snap) = self.redo.pop() else {
            return false;
        };
        self.undo.push(UndoSnap {
            lines: self.lines.clone(),
            anchor: self.anchor,
            caret: self.caret,
        });
        self.lines = snap.lines;
        self.anchor = snap.anchor;
        self.caret = snap.caret;
        self.dirty = true;
        self.recompute_decorations();
        true
    }

    pub fn selected_text(&self) -> String {
        if !self.has_selection() {
            return String::new();
        }
        let (s, e) = self.selection_range();
        if s.line == e.line {
            let line = &self.lines[s.line];
            let b0 = char_to_byte(line, s.col);
            let b1 = char_to_byte(line, e.col);
            return line[b0..b1].to_string();
        }
        let mut out = Vec::new();
        let b0 = char_to_byte(&self.lines[s.line], s.col);
        out.push(self.lines[s.line][b0..].to_string());
        for l in (s.line + 1)..e.line {
            out.push(self.lines[l].clone());
        }
        let b1 = char_to_byte(&self.lines[e.line], e.col);
        out.push(self.lines[e.line][..b1].to_string());
        out.join("\n")
    }

    fn delete_selection_raw(&mut self) {
        if !self.has_selection() {
            return;
        }
        let (s, e) = self.selection_range();
        if s.line == e.line {
            let b0 = char_to_byte(&self.lines[s.line], s.col);
            let b1 = char_to_byte(&self.lines[s.line], e.col);
            self.lines[s.line].replace_range(b0..b1, "");
        } else {
            let b0 = char_to_byte(&self.lines[s.line], s.col);
            let b1 = char_to_byte(&self.lines[e.line], e.col);
            let tail = self.lines[e.line][b1..].to_string();
            self.lines[s.line].truncate(b0);
            self.lines[s.line].push_str(&tail);
            self.lines.drain((s.line + 1)..=e.line);
        }
        self.anchor = s;
        self.caret = s;
    }

    pub fn from_binary(title: &str, path: Option<String>, bytes: Vec<u8>) -> Self {
        let hex_lines = crate::diff::format_hex_lines(&bytes, 1024 * 1024);
        let mut doc = Self::new_empty(title);
        doc.path = path;
        doc.encoding = "binary".into();
        doc.read_only = true;
        doc.hex_mode = true;
        doc.raw_bytes = bytes;
        doc.lines = if hex_lines.is_empty() { vec![String::new()] } else { hex_lines };
        doc.line_state = vec![0; doc.lines.len()];
        doc.spans = vec![Vec::new(); doc.lines.len()];
        doc
    }

    pub fn add_caret_vertical(&mut self, down: bool) {
        let base = self.extra_carets.last().copied().unwrap_or(self.caret);
        let next_line = if down {
            if base.line + 1 >= self.lines.len() { return; }
            base.line + 1
        } else {
            if base.line == 0 { return; }
            base.line - 1
        };
        let col = base.col.min(char_len(&self.lines[next_line]));
        let pos = Pos { line: next_line, col };
        if pos != self.caret && !self.extra_carets.contains(&pos) {
            self.extra_carets.push(pos);
        }
    }

    pub fn split_selection_into_lines(&mut self) {
        if !self.has_selection() {
            return;
        }
        let (s, e) = self.selected_line_range();
        self.extra_carets.clear();
        self.caret = Pos { line: s, col: char_len(&self.lines[s]) };
        self.anchor = self.caret;
        for li in (s + 1)..=e {
            self.extra_carets.push(Pos { line: li, col: char_len(&self.lines[li]) });
        }
    }

    pub fn clear_extra_carets(&mut self) {
        self.extra_carets.clear();
    }

    pub fn insert_str(&mut self, s: &str, now_ms: u64, force_undo: bool) {
        if self.read_only {
            return;
        }
        if !self.extra_carets.is_empty() && !s.contains('\n') {
            self.collapsed.clear();
            self.push_undo(now_ms, force_undo);
            let mut all = vec![self.caret];
            all.extend_from_slice(&self.extra_carets);
            all.sort_by(|a, b| b.cmp(a));
            let clen = char_len(s);
            for p in &all {
                if p.line < self.lines.len() {
                    let c = p.col.min(char_len(&self.lines[p.line]));
                    let b = char_to_byte(&self.lines[p.line], c);
                    self.lines[p.line].insert_str(b, s);
                }
            }
            self.caret.col += clen;
            self.anchor = self.caret;
            for p in &mut self.extra_carets {
                p.col += clen;
            }
            self.dirty = true;
            self.recompute_decorations();
            return;
        }
        self.collapsed.clear();
        self.push_undo(now_ms, force_undo);
        if self.has_selection() {
            self.delete_selection_raw();
        }
        let norm = s.replace("\r\n", "\n").replace('\r', "\n");
        let parts: Vec<&str> = norm.split('\n').collect();
        let l = self.caret.line;
        let b = char_to_byte(&self.lines[l], self.caret.col);
        if parts.len() == 1 {
            if self.overwrite_mode
                && char_len(parts[0]) == 1
                && self.caret.col < char_len(&self.lines[l])
            {
                let b1 = char_to_byte(&self.lines[l], self.caret.col + 1);
                self.lines[l].replace_range(b..b1, parts[0]);
            } else {
                self.lines[l].insert_str(b, parts[0]);
            }
            self.caret.col += char_len(parts[0]);
            self.mark_line_dirty(l);
        } else {
            let tail = self.lines[l][b..].to_string();
            self.lines[l].truncate(b);
            self.lines[l].push_str(parts[0]);
            self.sync_line_state_len();
            self.line_state[l] = 1;
            for (idx, mid) in parts[1..parts.len() - 1].iter().enumerate() {
                self.lines.insert(l + 1 + idx, (*mid).to_string());
                self.line_state.insert(l + 1 + idx, 1);
            }
            let last_idx = l + parts.len() - 1;
            let last_part = parts[parts.len() - 1];
            self.lines.insert(last_idx, format!("{}{}", last_part, tail));
            self.line_state.insert(last_idx, 1);
            self.caret = Pos {
                line: last_idx,
                col: char_len(last_part),
            };
        }
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn backspace(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.collapsed.clear();
        self.push_undo(now_ms, false);
        if self.has_selection() {
            self.delete_selection_raw();
        } else if self.caret.col > 0 {
            let l = self.caret.line;
            let b1 = char_to_byte(&self.lines[l], self.caret.col);
            let b0 = char_to_byte(&self.lines[l], self.caret.col - 1);
            self.lines[l].replace_range(b0..b1, "");
            self.caret.col -= 1;
            self.anchor = self.caret;
            self.mark_line_dirty(l);
        } else if self.caret.line > 0 {
            let l = self.caret.line;
            let prev_len = char_len(&self.lines[l - 1]);
            let cur = self.lines.remove(l);
            self.sync_line_state_len();
            self.line_state.remove(l);
            self.lines[l - 1].push_str(&cur);
            self.line_state[l - 1] = 1;
            self.caret = Pos {
                line: l - 1,
                col: prev_len,
            };
            self.anchor = self.caret;
        } else {
            return;
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn delete_forward(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.collapsed.clear();
        self.push_undo(now_ms, false);
        if self.has_selection() {
            self.delete_selection_raw();
        } else {
            let l = self.caret.line;
            let len = char_len(&self.lines[l]);
            if self.caret.col < len {
                let b0 = char_to_byte(&self.lines[l], self.caret.col);
                let b1 = char_to_byte(&self.lines[l], self.caret.col + 1);
                self.lines[l].replace_range(b0..b1, "");
                self.mark_line_dirty(l);
            } else if l + 1 < self.lines.len() {
                let next = self.lines.remove(l + 1);
                self.sync_line_state_len();
                self.line_state.remove(l + 1);
                self.lines[l].push_str(&next);
                self.line_state[l] = 1;
            } else {
                return;
            }
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn select_all(&mut self) {
        self.anchor = Pos { line: 0, col: 0 };
        let last = self.lines.len() - 1;
        self.caret = Pos {
            line: last,
            col: char_len(&self.lines[last]),
        };
    }

    pub fn move_caret(&mut self, pos: Pos, extend: bool) {
        let line = pos.line.min(self.lines.len().saturating_sub(1));
        let col = pos.col.min(char_len(&self.lines[line]));
        self.caret = Pos { line, col };
        if !extend {
            self.anchor = self.caret;
        }
    }

    pub fn move_left(&mut self, extend: bool) {
        if !extend && self.has_selection() {
            let (s, _) = self.selection_range();
            self.move_caret(s, false);
            return;
        }
        if self.caret.col > 0 {
            self.move_caret(Pos { line: self.caret.line, col: self.caret.col - 1 }, extend);
        } else if self.caret.line > 0 {
            let pl = self.caret.line - 1;
            self.move_caret(Pos { line: pl, col: char_len(&self.lines[pl]) }, extend);
        }
    }

    pub fn move_right(&mut self, extend: bool) {
        if !extend && self.has_selection() {
            let (_, e) = self.selection_range();
            self.move_caret(e, false);
            return;
        }
        let len = char_len(&self.lines[self.caret.line]);
        if self.caret.col < len {
            self.move_caret(Pos { line: self.caret.line, col: self.caret.col + 1 }, extend);
        } else if self.caret.line + 1 < self.lines.len() {
            self.move_caret(Pos { line: self.caret.line + 1, col: 0 }, extend);
        }
    }

    pub fn move_up(&mut self, extend: bool) {
        if self.caret.line > 0 {
            self.move_caret(Pos { line: self.caret.line - 1, col: self.caret.col }, extend);
        }
    }

    pub fn move_down(&mut self, extend: bool) {
        if self.caret.line + 1 < self.lines.len() {
            self.move_caret(Pos { line: self.caret.line + 1, col: self.caret.col }, extend);
        }
    }

    pub fn duplicate_line(&mut self, now_ms: u64) {
        self.push_undo(now_ms, true);
        let l = self.caret.line;
        let copy = self.lines[l].clone();
        self.lines.insert(l + 1, copy);
        self.caret.line += 1;
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn delete_line(&mut self, now_ms: u64) {
        self.push_undo(now_ms, true);
        let l = self.caret.line;
        if self.lines.len() == 1 {
            self.lines[0].clear();
            self.caret.col = 0;
        } else {
            self.lines.remove(l);
            if l >= self.lines.len() {
                self.caret.line = self.lines.len() - 1;
            }
            self.caret.col = self.caret.col.min(char_len(&self.lines[self.caret.line]));
        }
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn toggle_fold_at(&mut self, line: usize) {
        if self.collapsed.contains(&line) {
            self.collapsed.remove(&line);
        } else if self.fold_list.iter().any(|r| r.start == line) {
            self.collapsed.insert(line);
        }
    }

    pub fn fold_all(&mut self) {
        for r in &self.fold_list {
            self.collapsed.insert(r.start);
        }
    }

    pub fn unfold_all(&mut self) {
        self.collapsed.clear();
    }

    pub fn fold_to_level(&mut self, max_level: usize) {
        self.collapsed.clear();
        for r in &self.fold_list {
            let depth = self
                .fold_list
                .iter()
                .filter(|o| o.start < r.start && o.end >= r.end)
                .count();
            if depth + 1 >= max_level {
                self.collapsed.insert(r.start);
            }
        }
    }

    pub fn toggle_bookmark(&mut self) {
        let l = self.caret.line;
        if self.bookmarks.contains(&l) {
            self.bookmarks.remove(&l);
        } else {
            self.bookmarks.insert(l);
        }
    }

    pub fn next_bookmark(&mut self, forward: bool) -> bool {
        if self.bookmarks.is_empty() {
            return false;
        }
        let mut sorted: Vec<usize> = self.bookmarks.iter().copied().collect();
        sorted.sort_unstable();
        let cur = self.caret.line;
        let target = if forward {
            sorted.iter().copied().find(|&l| l > cur).unwrap_or(sorted[0])
        } else {
            sorted
                .iter()
                .rev()
                .copied()
                .find(|&l| l < cur)
                .unwrap_or(*sorted.last().unwrap())
        };
        self.move_caret(Pos { line: target, col: 0 }, false);
        true
    }

    pub fn clear_bookmarks(&mut self) {
        self.bookmarks.clear();
    }

    fn selected_line_range(&self) -> (usize, usize) {
        let (s, e) = self.selection_range();
        let end_line = if e.line > s.line && e.col == 0 {
            e.line - 1
        } else {
            e.line
        };
        (s.line, end_line)
    }

    pub fn move_line(&mut self, down: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        let (s, e) = self.selected_line_range();
        if (!down && s == 0) || (down && e + 1 >= self.lines.len()) {
            return;
        }
        self.push_undo(now_ms, true);
        if down {
            let moved = self.lines.remove(e + 1);
            self.lines.insert(s, moved);
            self.anchor.line += 1;
            self.caret.line += 1;
        } else {
            let moved = self.lines.remove(s - 1);
            self.lines.insert(e, moved);
            self.anchor.line -= 1;
            self.caret.line -= 1;
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn indent_lines(&mut self, increase: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = self.selected_line_range();
        let mut changed = false;
        for li in s..=e {
            if increase {
                self.lines[li].insert_str(0, "    ");
                changed = true;
            } else if self.lines[li].starts_with('\t') {
                self.lines[li].remove(0);
                changed = true;
            } else {
                let spaces = self.lines[li].chars().take(4).take_while(|c| *c == ' ').count();
                if spaces > 0 {
                    self.lines[li].drain(..spaces);
                    changed = true;
                }
            }
        }
        if changed {
            self.caret.col = self.caret.col.min(char_len(&self.lines[self.caret.line]));
            self.anchor.col = self.anchor.col.min(char_len(&self.lines[self.anchor.line]));
            self.dirty = true;
            self.recompute_decorations();
        }
    }

    pub fn toggle_line_comment(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        let tok = if self.comment_line.trim().is_empty() {
            "//".to_string()
        } else {
            self.comment_line.trim().to_string()
        };
        self.push_undo(now_ms, true);
        let (s, e) = self.selected_line_range();
        let all_commented = (s..=e).all(|li| {
            let t = self.lines[li].trim_start();
            t.is_empty() || t.starts_with(&tok)
        });
        for li in s..=e {
            if all_commented {
                if let Some(pos) = self.lines[li].find(&tok) {
                    let after = pos + tok.len();
                    let rm_len = if self.lines[li].as_bytes().get(after) == Some(&b' ') {
                        tok.len() + 1
                    } else {
                        tok.len()
                    };
                    self.lines[li].replace_range(pos..pos + rm_len, "");
                }
            } else if !self.lines[li].trim().is_empty() {
                let indent = self.lines[li].chars().take_while(|c| *c == ' ' || *c == '\t').map(|c| c.len_utf8()).sum::<usize>();
                self.lines[li].insert_str(indent, &format!("{} ", tok));
            }
        }
        self.caret.col = self.caret.col.min(char_len(&self.lines[self.caret.line]));
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn toggle_block_comment(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        let (bs, be) = if !self.comment_block.0.is_empty() && !self.comment_block.1.is_empty() {
            (self.comment_block.0.clone(), self.comment_block.1.clone())
        } else {
            ("/*".to_string(), "*/".to_string())
        };
        let sel = self.selected_text();
        if sel.is_empty() {
            return;
        }
        let trimmed = sel.trim();
        let next = if trimmed.starts_with(&bs) && trimmed.ends_with(&be) && trimmed.len() >= bs.len() + be.len() {
            trimmed[bs.len()..trimmed.len() - be.len()].trim().to_string()
        } else {
            format!("{} {} {}", bs, sel, be)
        };
        let (s, _) = self.selection_range();
        self.insert_str(&next, now_ms, true);
        self.anchor = s;
    }

    pub fn join_lines(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        let (s, e) = self.selected_line_range();
        let end = if e > s { e } else if s + 1 < self.lines.len() { s + 1 } else { return; };
        self.push_undo(now_ms, true);
        let mut joined = self.lines[s].trim_end().to_string();
        for li in (s + 1)..=end {
            let part = self.lines[li].trim();
            if !part.is_empty() {
                if !joined.is_empty() {
                    joined.push(' ');
                }
                joined.push_str(part);
            }
        }
        self.lines[s] = joined;
        self.lines.drain((s + 1)..=end);
        self.move_caret(Pos { line: s, col: char_len(&self.lines[s]) }, false);
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn sort_lines(&mut self, asc: bool, dedup: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        let mut slice: Vec<String> = self.lines[s..=e].to_vec();
        slice.sort_by(|a, b| if asc { a.cmp(b) } else { b.cmp(a) });
        if dedup {
            slice.dedup();
        }
        self.lines.splice(s..=e, slice);
        self.caret.line = s;
        self.caret.col = 0;
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn delete_duplicated_lines_keep_order(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        let mut seen = HashSet::new();
        let mut kept = Vec::new();
        for li in s..=e {
            if seen.insert(self.lines[li].clone()) {
                kept.push(self.lines[li].clone());
            }
        }
        self.lines.splice(s..=e, kept);
        self.move_caret(Pos { line: s.min(self.lines.len() - 1), col: 0 }, false);
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn delete_word(&mut self, forward: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        if self.has_selection() {
            self.delete_forward(now_ms);
            return;
        }
        let orig = self.caret;
        self.move_word(forward, true);
        if self.has_selection() {
            self.push_undo(now_ms, false);
            self.delete_selection_raw();
            self.dirty = true;
            self.recompute_decorations();
        } else {
            self.caret = orig;
            self.anchor = orig;
        }
    }

    pub fn insert_blank_line(&mut self, after: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let l = self.caret.line;
        let indent: String = self.lines[l].chars().take_while(|c| *c == ' ' || *c == '\t').collect();
        let target = if after { l + 1 } else { l };
        self.lines.insert(target, indent.clone());
        self.move_caret(Pos { line: target, col: char_len(&indent) }, false);
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn transpose_chars(&mut self, now_ms: u64) {
        if self.read_only || self.caret.col == 0 {
            return;
        }
        let l = self.caret.line;
        let mut chars: Vec<char> = self.lines[l].chars().collect();
        let c = self.caret.col;
        if c < chars.len() {
            self.push_undo(now_ms, true);
            chars.swap(c - 1, c);
            self.lines[l] = chars.into_iter().collect();
            self.move_caret(Pos { line: l, col: c + 1 }, false);
            self.dirty = true;
            self.recompute_decorations();
        }
    }

    pub fn align_lines(&mut self, mode: u8, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        let max_len = (s..=e).map(|li| char_len(self.lines[li].trim())).max().unwrap_or(0);
        for li in s..=e {
            let t = self.lines[li].trim().to_string();
            let tlen = char_len(&t);
            self.lines[li] = match mode {
                0 => t, // left
                1 => { // center
                    let pad = max_len.saturating_sub(tlen) / 2;
                    format!("{}{}", " ".repeat(pad), t)
                }
                _ => { // right
                    let pad = max_len.saturating_sub(tlen);
                    format!("{}{}", " ".repeat(pad), t)
                }
            };
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn paste_to_line_tails(&mut self, clip: &str, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (self.caret.line, self.caret.line)
        };
        let clean = clip.replace("\r\n", "\n").replace('\r', "\n");
        let clip_lines: Vec<&str> = clean.split('\n').collect();
        for (idx, li) in (s..=e).enumerate() {
            let add = clip_lines.get(idx).copied().unwrap_or(clip_lines[0]);
            self.lines[li].push_str(add);
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn select_all_occurrences(&mut self) -> usize {
        let target = if self.has_selection() {
            self.selected_text()
        } else if let Some((_, _, w)) = self.word_at(self.caret) {
            w
        } else {
            return 0;
        };
        if target.is_empty() || target.contains('\n') {
            return 0;
        }
        let mut hits = Vec::new();
        for (li, line) in self.lines.iter().enumerate() {
            let mut pos = 0;
            while let Some(found) = line[pos..].find(&target) {
                let b_end = pos + found + target.len();
                hits.push(Pos { line: li, col: char_len(&line[..b_end]) });
                pos = b_end;
            }
        }
        if hits.is_empty() {
            return 0;
        }
        self.caret = hits[0];
        self.anchor = self.caret;
        self.extra_carets = hits[1..].to_vec();
        self.extra_carets.len() + 1
    }

    pub fn delete_blank_lines(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        let mut kept = Vec::new();
        for li in s..=e {
            if !self.lines[li].trim().is_empty() {
                kept.push(self.lines[li].clone());
            }
        }
        if kept.is_empty() {
            kept.push(String::new());
        }
        self.lines.splice(s..=e, kept);
        self.move_caret(Pos { line: s.min(self.lines.len() - 1), col: 0 }, false);
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn trim_lines(&mut self, leading: bool, trailing: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        for li in s..=e {
            let mut cur = self.lines[li].as_str();
            if leading {
                cur = cur.trim_start();
            }
            if trailing {
                cur = cur.trim_end();
            }
            self.lines[li] = cur.to_string();
        }
        self.caret.col = self.caret.col.min(char_len(&self.lines[self.caret.line]));
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn delete_to_line_edge(&mut self, to_end: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let l = self.caret.line;
        let b = char_to_byte(&self.lines[l], self.caret.col);
        if to_end {
            self.lines[l].truncate(b);
        } else {
            self.lines[l].replace_range(..b, "");
            self.caret.col = 0;
        }
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn convert_tabs_spaces(&mut self, tab_to_space: bool, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        for line in &mut self.lines {
            if tab_to_space {
                *line = line.replace('\t', "    ");
            } else {
                *line = line.replace("    ", "\t");
            }
        }
        self.caret.col = self.caret.col.min(char_len(&self.lines[self.caret.line]));
        self.anchor = self.caret;
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn add_line_numbers(&mut self, now_ms: u64) {
        if self.read_only {
            return;
        }
        self.push_undo(now_ms, true);
        let (s, e) = if self.has_selection() {
            self.selected_line_range()
        } else {
            (0, self.lines.len().saturating_sub(1))
        };
        for (idx, li) in (s..=e).enumerate() {
            self.lines[li] = format!("{}. {}", idx + 1, self.lines[li]);
        }
        self.dirty = true;
        self.recompute_decorations();
    }

    pub fn transform_selection(&mut self, f: impl FnOnce(&str) -> String, now_ms: u64) {
        if !self.has_selection() {
            return;
        }
        let sel = self.selected_text();
        let next = f(&sel);
        let (s, _) = self.selection_range();
        self.insert_str(&next, now_ms, true);
        self.anchor = s;
    }

    pub fn transform_case(&mut self, upper: bool, now_ms: u64) {
        self.transform_selection(
            |s| if upper { s.to_uppercase() } else { s.to_lowercase() },
            now_ms,
        );
    }

    pub fn word_at(&self, pos: Pos) -> Option<(Pos, Pos, String)> {
        let line = self.lines.get(pos.line)?;
        let chars: Vec<char> = line.chars().collect();
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        let idx = if pos.col < chars.len() && is_w(chars[pos.col]) {
            pos.col
        } else if pos.col > 0 && is_w(chars[pos.col - 1]) {
            pos.col - 1
        } else {
            return None;
        };
        let mut s = idx;
        while s > 0 && is_w(chars[s - 1]) {
            s -= 1;
        }
        let mut e = idx + 1;
        while e < chars.len() && is_w(chars[e]) {
            e += 1;
        }
        let w: String = chars[s..e].iter().collect();
        Some((Pos { line: pos.line, col: s }, Pos { line: pos.line, col: e }, w))
    }

    pub fn select_current_word(&mut self) -> bool {
        if let Some((s, e, _)) = self.word_at(self.caret) {
            self.anchor = s;
            self.caret = e;
            return true;
        }
        false
    }

    pub fn move_word(&mut self, forward: bool, extend: bool) {
        let is_w = |c: char| c.is_alphanumeric() || c == '_';
        let mut l = self.caret.line;
        let mut c = self.caret.col;
        if forward {
            let len = char_len(&self.lines[l]);
            if c >= len {
                if l + 1 < self.lines.len() {
                    l += 1;
                    c = 0;
                }
            } else {
                let chars: Vec<char> = self.lines[l].chars().collect();
                while c < chars.len() && is_w(chars[c]) {
                    c += 1;
                }
                while c < chars.len() && !is_w(chars[c]) {
                    c += 1;
                }
            }
        } else if c == 0 {
            if l > 0 {
                l -= 1;
                c = char_len(&self.lines[l]);
            }
        } else {
            let chars: Vec<char> = self.lines[l].chars().collect();
            while c > 0 && !is_w(chars[c - 1]) {
                c -= 1;
            }
            while c > 0 && is_w(chars[c - 1]) {
                c -= 1;
            }
        }
        self.move_caret(Pos { line: l, col: c }, extend);
    }

    pub fn find_matching_brace(&self) -> Option<(Pos, Pos)> {
        let line = &self.lines[self.caret.line];
        let chars: Vec<char> = line.chars().collect();
        let pairs = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>')];
        let mut probe_col = None;
        let mut ch = '\0';
        if self.caret.col < chars.len() && pairs.iter().any(|&(a, b)| chars[self.caret.col] == a || chars[self.caret.col] == b) {
            probe_col = Some(self.caret.col);
            ch = chars[self.caret.col];
        } else if self.caret.col > 0 && pairs.iter().any(|&(a, b)| chars[self.caret.col - 1] == a || chars[self.caret.col - 1] == b) {
            probe_col = Some(self.caret.col - 1);
            ch = chars[self.caret.col - 1];
        }
        let col = probe_col?;
        let origin = Pos { line: self.caret.line, col };
        let (open, close, forward) = if let Some(&(o, c)) = pairs.iter().find(|&&(o, _)| o == ch) {
            (o, c, true)
        } else if let Some(&(o, c)) = pairs.iter().find(|&&(_, c)| c == ch) {
            (o, c, false)
        } else {
            return None;
        };

        let mut depth = 0i32;
        if forward {
            for li in origin.line..self.lines.len() {
                let cs: Vec<char> = self.lines[li].chars().collect();
                let start_c = if li == origin.line { origin.col } else { 0 };
                for ci in start_c..cs.len() {
                    if cs[ci] == open {
                        depth += 1;
                    } else if cs[ci] == close {
                        depth -= 1;
                        if depth == 0 {
                            return Some((origin, Pos { line: li, col: ci }));
                        }
                    }
                }
            }
        } else {
            for li in (0..=origin.line).rev() {
                let cs: Vec<char> = self.lines[li].chars().collect();
                let end_c = if li == origin.line { origin.col } else { cs.len().saturating_sub(1) };
                if cs.is_empty() {
                    continue;
                }
                for ci in (0..=end_c.min(cs.len() - 1)).rev() {
                    if cs[ci] == close {
                        depth += 1;
                    } else if cs[ci] == open {
                        depth -= 1;
                        if depth == 0 {
                            return Some((origin, Pos { line: li, col: ci }));
                        }
                    }
                }
            }
        }
        None
    }

    pub fn jump_out_of_pair(&mut self) -> bool {
        let line = &self.lines[self.caret.line];
        let chars: Vec<char> = line.chars().collect();
        for ci in self.caret.col..chars.len() {
            if matches!(chars[ci], ')' | ']' | '}' | '"' | '\'' | '`') {
                self.move_caret(Pos { line: self.caret.line, col: ci + 1 }, false);
                return true;
            }
        }
        false
    }

    pub fn find_next_opt(&mut self, query: &str, case_sensitive: bool, use_regex: bool) -> bool {
        if query.is_empty() {
            return false;
        }
        if use_regex {
            let pat = if case_sensitive {
                query.to_string()
            } else {
                format!("(?i){}", query)
            };
            let Ok(re) = Regex::new(&pat) else {
                return false;
            };
            let start_line = self.caret.line;
            let n = self.lines.len();
            for offset in 0..=n {
                let li = (start_line + offset) % n;
                let line = &self.lines[li];
                let min_byte = if offset == 0 { char_to_byte(line, self.caret.col) } else { 0 };
                if let Ok(Some(m)) = re.find_from_pos(line, min_byte) {
                    if m.end() > m.start() {
                        let c_start = char_len(&line[..m.start()]);
                        let c_end = char_len(&line[..m.end()]);
                        self.anchor = Pos { line: li, col: c_start };
                        self.caret = Pos { line: li, col: c_end };
                        return true;
                    }
                }
            }
            return false;
        }
        self.find_next(query, case_sensitive)
    }

    pub fn find_prev_opt(&mut self, query: &str, case_sensitive: bool, use_regex: bool) -> bool {
        if query.is_empty() {
            return false;
        }
        let (sel_s, _) = self.selection_range();
        let n = self.lines.len();
        if use_regex {
            let pat = if case_sensitive {
                query.to_string()
            } else {
                format!("(?i){}", query)
            };
            let Ok(re) = Regex::new(&pat) else {
                return false;
            };
            for offset in 0..=n {
                let li = (sel_s.line + n - (offset % n)) % n;
                let line = &self.lines[li];
                let max_byte = if offset == 0 { char_to_byte(line, sel_s.col) } else { line.len() };
                let slice = &line[..max_byte.min(line.len())];
                let mut last_hit = None;
                let mut pos = 0usize;
                while let Ok(Some(m)) = re.find_from_pos(slice, pos) {
                    if m.end() > m.start() {
                        last_hit = Some((m.start(), m.end()));
                        pos = m.end();
                    } else {
                        break;
                    }
                }
                if let Some((bs, be)) = last_hit {
                    self.anchor = Pos { line: li, col: char_len(&line[..bs]) };
                    self.caret = Pos { line: li, col: char_len(&line[..be]) };
                    return true;
                }
            }
            return false;
        }

        let q = if case_sensitive { query.to_string() } else { query.to_lowercase() };
        for offset in 0..=n {
            let li = (sel_s.line + n - (offset % n)) % n;
            let line = &self.lines[li];
            let max_byte = if offset == 0 { char_to_byte(line, sel_s.col) } else { line.len() };
            let slice = &line[..max_byte.min(line.len())];
            let hay = if case_sensitive { slice.to_string() } else { slice.to_lowercase() };
            if let Some(bs) = hay.rfind(&q) {
                let be = bs + q.len();
                self.anchor = Pos { line: li, col: char_len(&line[..bs]) };
                self.caret = Pos { line: li, col: char_len(&line[..be]) };
                return true;
            }
        }
        false
    }

    pub fn find_next(&mut self, query: &str, case_sensitive: bool) -> bool {
        if query.is_empty() {
            return false;
        }
        let q = if case_sensitive { query.to_string() } else { query.to_lowercase() };
        let start_line = self.caret.line;
        let n = self.lines.len();
        for offset in 0..=n {
            let li = (start_line + offset) % n;
            let line = &self.lines[li];
            let hay = if case_sensitive { line.clone() } else { line.to_lowercase() };
            let min_byte = if offset == 0 {
                char_to_byte(line, self.caret.col)
            } else {
                0
            };
            if min_byte <= hay.len() {
                if let Some(pos) = hay[min_byte..].find(&q) {
                    let b_start = min_byte + pos;
                    let b_end = b_start + q.len();
                    let c_start = char_len(&line[..b_start]);
                    let c_end = char_len(&line[..b_end]);
                    self.anchor = Pos { line: li, col: c_start };
                    self.caret = Pos { line: li, col: c_end };
                    return true;
                }
            }
        }
        false
    }

    pub fn replace_current_opt(&mut self, query: &str, replacement: &str, case_sensitive: bool, use_regex: bool, now_ms: u64) -> bool {
        if self.has_selection() {
            if use_regex {
                let pat = if case_sensitive {
                    format!("^(?:{})$", query)
                } else {
                    format!("(?i)^(?:{})$", query)
                };
                if let Ok(re) = Regex::new(&pat) {
                    let sel = self.selected_text();
                    if re.is_match(&sel).unwrap_or(false) {
                        let rep = re.replace(&sel, replacement).into_owned();
                        self.insert_str(&rep, now_ms, true);
                        self.find_next_opt(query, case_sensitive, true);
                        return true;
                    }
                }
            } else {
                return self.replace_current(query, replacement, case_sensitive, now_ms);
            }
        }
        self.find_next_opt(query, case_sensitive, use_regex)
    }

    pub fn replace_current(&mut self, query: &str, replacement: &str, case_sensitive: bool, now_ms: u64) -> bool {
        if self.has_selection() {
            let sel = self.selected_text();
            let matched = if case_sensitive {
                sel == query
            } else {
                sel.eq_ignore_ascii_case(query)
            };
            if matched {
                self.insert_str(replacement, now_ms, true);
                self.find_next(query, case_sensitive);
                return true;
            }
        }
        self.find_next(query, case_sensitive)
    }

    pub fn replace_all_opt(&mut self, query: &str, replacement: &str, case_sensitive: bool, use_regex: bool, now_ms: u64) -> usize {
        if !use_regex {
            return self.replace_all(query, replacement, case_sensitive, now_ms);
        }
        if query.is_empty() || self.read_only {
            return 0;
        }
        let pat = if case_sensitive {
            query.to_string()
        } else {
            format!("(?i){}", query)
        };
        let Ok(re) = Regex::new(&pat) else {
            return 0;
        };
        self.push_undo(now_ms, true);
        let mut count = 0usize;
        for line in &mut self.lines {
            let c = re.find_iter(line).count();
            if c > 0 {
                *line = re.replace_all(line, replacement).into_owned();
                count += c;
            }
        }
        if count > 0 {
            self.dirty = true;
            self.recompute_decorations();
        }
        count
    }

    pub fn replace_all(&mut self, query: &str, replacement: &str, case_sensitive: bool, now_ms: u64) -> usize {
        if query.is_empty() || self.read_only {
            return 0;
        }
        self.push_undo(now_ms, true);
        let mut count = 0usize;
        for line in &mut self.lines {
            if case_sensitive {
                let c = line.matches(query).count();
                if c > 0 {
                    *line = line.replace(query, replacement);
                    count += c;
                }
            } else {
                let ql = query.to_lowercase();
                let mut out = String::with_capacity(line.len());
                let mut rest = line.as_str();
                let mut hit = 0usize;
                while let Some(pos) = rest.to_lowercase().find(&ql) {
                    out.push_str(&rest[..pos]);
                    out.push_str(replacement);
                    rest = &rest[pos + ql.len()..];
                    hit += 1;
                }
                if hit > 0 {
                    out.push_str(rest);
                    *line = out;
                    count += hit;
                }
            }
        }
        if count > 0 {
            self.dirty = true;
            self.recompute_decorations();
        }
        count
    }

    pub fn stats(&self) -> tools::DocStats {
        tools::compute_stats(&self.lines)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edit_and_bookmark_ops() {
        let mut d = Document::new_empty("test.txt");
        d.insert_str("beta\nalpha\n\nalpha\ngamma", 10, true);
        d.sort_lines(true, true, 20);
        assert_eq!(d.lines[0], "");
        d.delete_blank_lines(30);
        assert_eq!(d.lines, vec!["alpha", "beta", "gamma"]);
        d.add_line_numbers(40);
        assert_eq!(d.lines[0], "1. alpha");
        d.toggle_bookmark();
        assert!(d.bookmarks.contains(&0));
        assert_eq!(d.replace_all_opt(r"(\d+)\.", "[$1]", true, true, 50), 3);
        assert_eq!(d.lines[0], "[1] alpha");

        let mut d2 = Document::new_empty("dup.txt");
        d2.insert_str("foo\nbar\nfoo\nbaz", 60, true);
        d2.delete_duplicated_lines_keep_order(70);
        assert_eq!(d2.lines, vec!["foo", "bar", "baz"]);
        d2.caret = Pos { line: 0, col: 0 };
        d2.anchor = d2.caret;
        assert!(d2.select_all_occurrences() >= 1);

        let mut d3 = Document::new_empty("prev.txt");
        d3.insert_str("abc 1\nabc 2\nabc 3", 80, true);
        d3.caret = Pos { line: 2, col: 5 };
        d3.anchor = d3.caret;
        assert!(d3.find_prev_opt("abc", true, false));
        assert_eq!(d3.caret.line, 2);
        assert!(d3.find_prev_opt("abc", true, false));
        assert_eq!(d3.caret.line, 1);

        d3.anchor = Pos { line: 0, col: 0 };
        d3.caret = Pos { line: 1, col: 3 };
        assert!(d3.pos_in_selection(Pos { line: 0, col: 2 }));
        assert!(!d3.pos_in_selection(Pos { line: 2, col: 0 }));
        assert_eq!(d3.selection_stats(), Some((9, 2)));
        assert_eq!(default_ext_for_syntax("txt.mac"), "txt");
        assert_eq!(default_ext_for_syntax("python.mac"), "py");
        let py_filters = save_filters_for_syntax("python.mac");
        assert_eq!(py_filters.first().map(|f| f.0), Some("Python (*.py)"));
        assert_eq!(py_filters.last().map(|f| f.0), Some("所有文件 (*.*)"));
    }

    #[test]
    fn v220_editor_features_work() {
        let mut d = Document::new_empty("v220.rs");
        d.insert_char_with_autopair("(", true, 1);
        assert_eq!(d.lines[0], "()");
        assert_eq!(d.caret.col, 1);
        d.insert_char_with_autopair(")", true, 2);
        assert_eq!(d.lines[0], "()");
        assert_eq!(d.caret.col, 2);
        assert_eq!(d.line_state[0], 1);
        d.mark_saved_lines();
        assert_eq!(d.line_state[0], 2);

        d.overwrite_mode = true;
        d.caret = Pos { line: 0, col: 0 };
        d.anchor = d.caret;
        d.insert_str("[", 3, true);
        assert_eq!(d.lines[0], "[)");
        d.overwrite_mode = false;

        d.set_user_marker("alpha", 2);
        assert_eq!(d.user_markers.len(), 1);
        d.clear_user_markers();
        assert!(d.user_markers.is_empty());

        d.insert_str("foobar foobaz", 4, true);
        let comps = d.collect_completions("foo", &["foox".to_string()]);
        assert!(comps.iter().any(|c| c == "foobar"));
        assert!(comps.iter().any(|c| c == "foox"));

        let urls = Document::find_url_spans("see https://example.com/a and mailto:hi@b.com!");
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0].2, "https://example.com/a");
    }

    #[test]
    fn v230_edit_and_offset_ops() {
        let mut d = Document::new_empty("v230.txt");
        d.insert_str("  hello world\nsecond line", 1, true);
        d.caret = Pos { line: 0, col: 4 };
        d.anchor = d.caret;
        d.select_current_line();
        assert_eq!(d.selected_text(), "  hello world");

        d.caret = Pos { line: 0, col: 8 };
        d.anchor = d.caret;
        d.delete_word_right(2);
        assert_eq!(d.lines[0], "  hello ");

        d.delete_word_left(3);
        assert_eq!(d.lines[0], "  ");

        d.caret = Pos { line: 0, col: 2 };
        d.anchor = d.caret;
        d.paste_indented("a\nb", 4);
        assert_eq!(d.lines[0], "  a");
        assert_eq!(d.lines[1], "  b");

        let mut d2 = Document::new_empty("bm.txt");
        d2.insert_str("one\ntwo\nthree", 10, true);
        d2.bookmarks.insert(0);
        d2.bookmarks.insert(2);
        assert_eq!(d2.copy_or_cut_bookmarked_lines(false, 11), "one\nthree");
        assert_eq!(d2.copy_or_cut_bookmarked_lines(true, 12), "one\nthree");
        assert_eq!(d2.lines, vec!["two"]);

        let off = d2.pos_to_offset(Pos { line: 0, col: 2 });
        assert_eq!(off, 2);
        assert_eq!(d2.offset_to_pos(2), Pos { line: 0, col: 2 });
    }
}
