// EverEdit .mac 语法定义解释器（移植自 js/core/mac.mjs）
// 直接解释 syntax/*.mac 与 *.kwd，支持 Include / Sub / 标识符大小写不敏感 / 正则降级链。

use fancy_regex::Regex;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use crate::fold::FoldMeta;

fn rx_cache(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).unwrap())
}

#[derive(Clone, Debug)]
pub struct CaptureRule {
    pub group: usize,
    pub color: i32,
}

#[derive(Clone, Debug)]
pub struct ItemRule {
    pub color: i32,
    pub pattern: String,
    pub captures: Vec<CaptureRule>,
    pub dead: bool,
}

#[derive(Clone, Debug)]
pub struct WordRule {
    pub color: i32,
    pub words: HashSet<String>,
}

#[derive(Clone, Debug, Default)]
pub struct RegionNode {
    pub is_parser: bool,
    pub color: i32,
    pub start: String,
    pub end: String,
    pub multiline: bool,
    pub regions: Vec<RegionNode>,
    pub items: Vec<ItemRule>,
    pub words: Vec<WordRule>,
    pub meta: HashMap<String, String>,
    pub fold_start: Option<String>,
    pub fold_end: Option<String>,
    pub unfold_start: Option<String>,
    pub indent_start: Option<String>,
    pub fold_any_texts: Vec<(usize, String)>,
    pub dead: bool,
}

impl RegionNode {
    pub fn new_parser() -> Self {
        Self {
            is_parser: true,
            color: -1,
            ..Default::default()
        }
    }

    pub fn new_region(color: i32, start: String, end: String, multiline: bool) -> Self {
        Self {
            is_parser: false,
            color,
            start,
            end,
            multiline,
            ..Default::default()
        }
    }

    pub fn collect_fold_metas(&self) -> Vec<FoldMeta> {
        let mut out = Vec::new();
        let mut seen = HashSet::new();
        fn walk(n: &RegionNode, out: &mut Vec<FoldMeta>, seen: &mut HashSet<String>) {
            let method = n.meta.get("foldingmethod").cloned().unwrap_or_default();
            let fs = n.fold_start.clone();
            let fe = n.fold_end.clone().or_else(|| n.unfold_start.clone());
            let is = n.indent_start.clone();
            let fat = n.fold_any_texts.clone();
            if fs.is_some() || is.is_some() || !method.is_empty() || !fat.is_empty() {
                let key = format!("{:?}|{:?}|{:?}|{}|{:?}", fs, fe, is, method, fat);
                if seen.insert(key) {
                    out.push(FoldMeta {
                        fold_start: fs,
                        fold_end: fe,
                        indent_start: is,
                        folding_method: method,
                        fold_any_texts: fat,
                    });
                }
            }
            for r in &n.regions {
                walk(r, out, seen);
            }
        }
        walk(self, &mut out, &mut seen);
        out
    }
}

#[derive(Clone, Debug)]
pub struct ParseError {
    pub line: usize,
    pub text: String,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct InterpretResult {
    pub root: RegionNode,
    pub errors: Vec<ParseError>,
    pub notes: Vec<ParseError>,
    pub color_table: HashMap<i32, String>,
    pub region_count: usize,
    pub item_count: usize,
    pub word_count: usize,
}

fn make_word(color: i32, list: &str) -> WordRule {
    let mut words = HashSet::new();
    for w in list.split_whitespace() {
        if !w.is_empty() {
            words.insert(w.to_lowercase());
        }
    }
    WordRule { color, words }
}

fn parse_kwd(text: &str) -> Vec<(i32, Vec<String>)> {
    let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut sections: Vec<(i32, Vec<String>)> = Vec::new();
    let mut cur_idx: Option<usize> = None;
    for raw in stripped.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        if let Some(rest) = line.strip_prefix('#') {
            let color = rest
                .split(',')
                .next()
                .and_then(|x| x.trim().parse::<i32>().ok())
                .unwrap_or(-1);
            sections.push((color, Vec::new()));
            cur_idx = Some(sections.len() - 1);
            continue;
        }
        if cur_idx.is_none() {
            sections.push((-1, Vec::new()));
            cur_idx = Some(sections.len() - 1);
        }
        if let Some(idx) = cur_idx {
            sections[idx].1.push(line.to_string());
        }
    }
    sections
}

// ---------- 词法：拆语句 ----------

fn paren_balanced(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'"' {
            if in_str && i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                i += 2;
                continue;
            }
            in_str = !in_str;
            i += 1;
            continue;
        }
        if !in_str {
            if c == b'(' {
                depth += 1;
            } else if c == b')' {
                depth -= 1;
            }
        }
        i += 1;
    }
    depth <= 0 && !in_str
}

fn strip_trailing_comment(s: &str) -> &str {
    let bytes = s.as_bytes();
    let mut in_str = false;
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'"' {
            if in_str && i + 1 < bytes.len() && bytes[i + 1] == b'"' {
                i += 2;
                continue;
            }
            in_str = !in_str;
            i += 1;
            continue;
        }
        if !in_str && c == b'\'' {
            return &s[..i];
        }
        i += 1;
    }
    s
}

fn trim_statement_parens(s: &str) -> String {
    let mut depth = 0i32;
    let mut in_str = false;
    let mut extra = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            if in_str && i + 1 < chars.len() && chars[i + 1] == '"' {
                i += 2;
                continue;
            }
            in_str = !in_str;
            i += 1;
            continue;
        }
        if !in_str {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                if depth == 0 {
                    extra.push(i);
                } else {
                    depth -= 1;
                }
            }
        }
        i += 1;
    }
    if extra.is_empty() {
        return s.to_string();
    }
    let drop: HashSet<usize> = extra.into_iter().collect();
    chars
        .into_iter()
        .enumerate()
        .filter(|(idx, _)| !drop.contains(idx))
        .map(|(_, ch)| ch)
        .collect()
}

#[derive(Clone, Debug)]
struct Stmt {
    text: String,
    line: usize,
}

fn split_statements(src: &str) -> Vec<Stmt> {
    let stripped = src.strip_prefix('\u{FEFF}').unwrap_or(src);
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut start_line = 0;
    for (n, raw) in stripped.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('\'') {
            continue;
        }
        if buf.is_empty() {
            start_line = n + 1;
        } else {
            buf.push(' ');
        }
        buf.push_str(line);
        if paren_balanced(&buf) {
            let cleaned = trim_statement_parens(strip_trailing_comment(&buf)).trim().to_string();
            if !cleaned.is_empty() {
                out.push(Stmt {
                    text: cleaned,
                    line: start_line,
                });
            }
            buf.clear();
        }
    }
    if !buf.trim().is_empty() {
        let cleaned = trim_statement_parens(strip_trailing_comment(&buf)).trim().to_string();
        if !cleaned.is_empty() {
            out.push(Stmt {
                text: cleaned,
                line: start_line,
            });
        }
    }
    out
}

fn split_args(s: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            if in_str && i + 1 < chars.len() && chars[i + 1] == '"' {
                cur.push_str("\"\"");
                i += 2;
                continue;
            }
            in_str = !in_str;
            cur.push(c);
            i += 1;
            continue;
        }
        if !in_str {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
            } else if c == ',' && depth == 0 {
                args.push(cur.trim().to_string());
                cur.clear();
                i += 1;
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    if !cur.trim().is_empty() {
        args.push(cur.trim().to_string());
    }
    args
}

fn unquote(lit: &str) -> String {
    if lit.len() < 2 {
        return String::new();
    }
    lit[1..lit.len() - 1].replace("\"\"", "\"")
}

fn split_top_level_concat(s: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut cur = String::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            if in_str && i + 1 < chars.len() && chars[i + 1] == '"' {
                cur.push_str("\"\"");
                i += 2;
                continue;
            }
            in_str = !in_str;
            cur.push(c);
            i += 1;
            continue;
        }
        if !in_str {
            if c == '(' {
                depth += 1;
            } else if c == ')' {
                depth -= 1;
            } else if c == '&' && depth == 0 {
                let t = cur.trim().to_string();
                if !t.is_empty() {
                    parts.push(t);
                }
                cur.clear();
                i += 1;
                continue;
            }
        }
        cur.push(c);
        i += 1;
    }
    let t = cur.trim().to_string();
    if !t.is_empty() {
        parts.push(t);
    }
    parts
}

fn escape_regex_literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() * 2);
    for ch in s.chars() {
        if matches!(ch, '.' | '*' | '+' | '?' | '^' | '$' | '(' | ')' | '{' | '}' | '[' | ']' | '|' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

fn to_regexp_source(value: &str) -> String {
    if value.len() > 2 && value.starts_with('+') && value.ends_with('+') {
        return escape_regex_literal(&value[1..value.len() - 1]);
    }
    static RE1: OnceLock<Regex> = OnceLock::new();
    static RE2: OnceLock<Regex> = OnceLock::new();
    // 抹平量词里的空格，例如 \w{1, 40} -> \w{1,40}
    let s1 = rx_cache(&RE1, r"\{\s*(\d+)\s*,\s*(\d+)\s*\}").replace_all(value, "{$1,$2}");
    let s2 = rx_cache(&RE2, r"\{\s*(\d+)\s*\}").replace_all(&s1, "{$1}").into_owned();
    // 展开 PCRE \Q...\E 字面量段
    if s2.contains(r"\Q") {
        let mut out = String::with_capacity(s2.len());
        let mut rest = s2.as_str();
        while let Some(pos) = rest.find(r"\Q") {
            out.push_str(&rest[..pos]);
            let after = &rest[pos + 2..];
            if let Some(end) = after.find(r"\E") {
                out.push_str(&escape_regex_literal(&after[..end]));
                rest = &after[end + 2..];
            } else {
                out.push_str(&escape_regex_literal(after));
                rest = "";
                break;
            }
        }
        out.push_str(rest);
        return out;
    }
    s2
}

// ---------- 正则降级链 ----------

fn skip_class(chars: &[char], i: usize) -> usize {
    let mut j = i + 1;
    if j < chars.len() && chars[j] == '^' {
        j += 1;
    }
    if j < chars.len() && chars[j] == ']' {
        j += 1;
    }
    while j < chars.len() {
        if chars[j] == '\\' {
            j += 2;
            continue;
        }
        if chars[j] == ']' {
            return j;
        }
        j += 1;
    }
    chars.len().saturating_sub(1)
}

fn match_paren(chars: &[char], i: usize) -> Option<usize> {
    let mut depth = 0i32;
    let mut j = i;
    while j < chars.len() {
        let c = chars[j];
        if c == '\\' {
            j += 2;
            continue;
        }
        if c == '[' {
            j = skip_class(chars, j) + 1;
            continue;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
            if depth == 0 {
                return Some(j);
            }
        }
        j += 1;
    }
    None
}

fn escape_bare_quantifiers(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut prev = '\0';
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            out.push(c);
            if i + 1 < chars.len() {
                out.push(chars[i + 1]);
            }
            prev = 'x';
            i += 2;
            continue;
        }
        if c == '[' {
            let j = skip_class(&chars, i);
            for k in i..=j.min(chars.len() - 1) {
                out.push(chars[k]);
            }
            prev = 'x';
            i = j + 1;
            continue;
        }
        if (c == '+' || c == '*' || c == '?') && prev == '|' {
            out.push('\\');
            out.push(c);
            prev = 'x';
            i += 1;
            continue;
        }
        if (c == '+' || c == '*') && prev == '(' {
            out.push('\\');
            out.push(c);
            prev = 'x';
            i += 1;
            continue;
        }
        out.push(c);
        prev = c;
        i += 1;
    }
    out
}

fn drop_extra_closers(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut depth = 0i32;
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            out.push(c);
            if i + 1 < chars.len() {
                out.push(chars[i + 1]);
            }
            i += 2;
            continue;
        }
        if c == '[' {
            let j = skip_class(&chars, i);
            for k in i..=j.min(chars.len() - 1) {
                out.push(chars[k]);
            }
            i = j + 1;
            continue;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            if depth == 0 {
                i += 1;
                continue;
            }
            depth -= 1;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn expand_recursion(src: &str) -> String {
    static R1: OnceLock<Regex> = OnceLock::new();
    static R2: OnceLock<Regex> = OnceLock::new();
    let s1 = rx_cache(&R1, r"\(\?R\d*\)").replace_all(src, "[^()]*");
    rx_cache(&R2, r"\(\?\d+\)").replace_all(&s1, "[^()]*").into_owned()
}

/// 去掉 fancy-regex 不支持的复杂 lookbehind（如变长/嵌套 lookbehind），退化为不限制前文或保留主体
fn simplify_lookbehind(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\\' {
            out.push(chars[i]);
            if i + 1 < chars.len() {
                out.push(chars[i + 1]);
            }
            i += 2;
            continue;
        }
        if chars[i] == '[' {
            let j = skip_class(&chars, i);
            for k in i..=j.min(chars.len() - 1) {
                out.push(chars[k]);
            }
            i = j + 1;
            continue;
        }
        if chars[i] == '('
            && chars.get(i + 1) == Some(&'?')
            && chars.get(i + 2) == Some(&'<')
            && matches!(chars.get(i + 3), Some('=' | '!'))
        {
            if let Some(end) = match_paren(&chars, i) {
                if i == 0 && chars[i + 3] == '=' {
                    let inner: String = chars[i + 4..end].iter().collect();
                    if let Some(rest) = inner.strip_prefix('^') {
                        // 将 (?<=^REST) 改写为 ^(?:REST)，保留行首约束而不破坏捕获组编号
                        out.push_str("^(?:");
                        out.push_str(rest);
                        out.push(')');
                        i = end + 1;
                        continue;
                    }
                }
                i = end + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn split_top_level_alt(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut parts = Vec::new();
    let mut depth = 0i32;
    let mut cur = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            cur.push(c);
            if i + 1 < chars.len() {
                cur.push(chars[i + 1]);
            }
            i += 2;
            continue;
        }
        if c == '[' {
            let j = skip_class(&chars, i);
            for k in i..=j.min(chars.len() - 1) {
                cur.push(chars[k]);
            }
            i = j + 1;
            continue;
        }
        if c == '(' {
            depth += 1;
        } else if c == ')' {
            depth -= 1;
        } else if c == '|' && depth == 0 {
            parts.push(cur);
            cur = String::new();
            i += 1;
            continue;
        }
        cur.push(c);
        i += 1;
    }
    parts.push(cur);
    parts
}

fn group_count(src: &str) -> usize {
    let chars: Vec<char> = src.chars().collect();
    let mut n = 0;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            i += 2;
            continue;
        }
        if c == '[' {
            i = skip_class(&chars, i) + 1;
            continue;
        }
        if c == '(' {
            if chars.get(i + 1) != Some(&'?') {
                n += 1;
            } else {
                let c2 = chars.get(i + 2).copied().unwrap_or('\0');
                if c2 == '<' {
                    let c3 = chars.get(i + 3).copied().unwrap_or('\0');
                    if c3 != '=' && c3 != '!' {
                        n += 1;
                    }
                } else if c2 == '\'' || c2 == 'P' {
                    n += 1;
                }
            }
        }
        i += 1;
    }
    n
}

fn convert_conditionals(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            out.push(c);
            if i + 1 < chars.len() {
                out.push(chars[i + 1]);
            }
            i += 2;
            continue;
        }
        if c == '[' {
            let j = skip_class(&chars, i);
            for k in i..=j.min(chars.len() - 1) {
                out.push(chars[k]);
            }
            i = j + 1;
            continue;
        }
        if c == '(' && chars.get(i + 1) == Some(&'?') && chars.get(i + 2) == Some(&'(') {
            if let Some(end) = match_paren(&chars, i) {
                let inner: String = chars[i + 2..end].iter().collect();
                let inner_chars: Vec<char> = inner.chars().collect();
                if inner_chars.get(0) == Some(&'(') && inner_chars.get(1) == Some(&'?') {
                    if let Some(a_end) = match_paren(&inner_chars, 0) {
                        let rest: String = inner_chars[a_end + 1..].iter().collect();
                        let parts = split_top_level_alt(&rest);
                        let a = parts.first().cloned().unwrap_or_default();
                        let b = if parts.len() > 1 { parts[1..].join("|") } else { String::new() };
                        let ga = group_count(&a);
                        let gb = group_count(&b);
                        let pa = if ga < gb { format!("{}{}", a, "()?".repeat(gb - ga)) } else { a };
                        let pb = if gb < ga { format!("{}{}", b, "()?".repeat(ga - gb)) } else { b };
                        out.push_str(&format!("(?:{}|{})", pa, pb));
                        i = end + 1;
                        continue;
                    }
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

fn compile_pattern(raw: &str) -> (bool, String, Vec<&'static str>) {
    let base = to_regexp_source(raw);
    if Regex::new(&base).is_ok() {
        return (true, base, Vec::new());
    }
    let steps: [(fn(&str) -> String, &'static str); 5] = [
        (escape_bare_quantifiers, "量词跟在定界符后按字面量处理"),
        (drop_extra_closers, "去掉多余的右括号"),
        (expand_recursion, "递归 (?R) 降为一层嵌套"),
        (convert_conditionals, "条件组 (?(?=…)) 降为普通分组"),
        (simplify_lookbehind, "复杂 lookbehind 降级"),
    ];
    let mut cur = base.clone();
    let mut notes = Vec::new();
    for (func, label) in steps {
        let next = func(&cur);
        if next == cur {
            continue;
        }
        cur = next;
        notes.push(label);
        if Regex::new(&cur).is_ok() {
            let t = cur.trim();
            if matches!(t, "" | "." | ".+" | ".*" | ".+?" | ".*?") {
                return (false, base, Vec::new());
            }
            return (true, cur, notes);
        }
    }
    (false, base, Vec::new())
}

const DEAD_PATTERN: &str = "(?!)";

#[derive(Clone, Debug)]
enum Val {
    Num(i32),
    Str(String),
    Bool(bool),
    Node(usize), // 节点句柄，指向 arena
    None,
}

pub fn interpret(source: &str, files: &HashMap<String, String>, entry_file: &str) -> InterpretResult {
    let mut arena: Vec<RegionNode> = Vec::new();
    let mut item_arena: Vec<ItemRule> = Vec::new();
    let mut word_arena: Vec<WordRule> = Vec::new();
    let mut env_vals: HashMap<String, Val> = HashMap::new();
    let mut env_item: HashMap<String, usize> = HashMap::new();
    let mut env_word: HashMap<String, usize> = HashMap::new();
    let mut color_table: HashMap<i32, String> = HashMap::new();
    let mut procs: HashMap<String, Vec<Stmt>> = HashMap::new();
    let mut errors: Vec<ParseError> = Vec::new();
    let mut notes: Vec<ParseError> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut root_idx: Option<usize> = None;

    let mut lower_files: HashMap<String, &str> = HashMap::new();
    for (k, v) in files {
        lower_files.insert(k.to_lowercase(), v.as_str());
    }

    env_vals.insert("script_path".into(), Val::Str(r"C:\Program Files\MiniEdit\syntax".into()));
    env_vals.insert("script_name".into(), Val::Str(entry_file.into()));

    struct Ctx<'a> {
        arena: &'a mut Vec<RegionNode>,
        item_arena: &'a mut Vec<ItemRule>,
        word_arena: &'a mut Vec<WordRule>,
        env_vals: &'a mut HashMap<String, Val>,
        env_item: &'a mut HashMap<String, usize>,
        env_word: &'a mut HashMap<String, usize>,
        color_table: &'a mut HashMap<i32, String>,
        errors: &'a mut Vec<ParseError>,
        notes: &'a mut Vec<ParseError>,
        lower_files: &'a HashMap<String, &'a str>,
        root_idx: &'a mut Option<usize>,
    }

    #[derive(Clone, Debug)]
    enum ExprRes {
        Num(i32),
        Str(String),
        Bool(bool),
        Region(usize),
        Item(usize),
        Word(usize),
        Void,
    }

    fn eval_expr(raw: &str, stmt: &Stmt, ctx: &mut Ctx<'_>) -> Option<ExprRes> {
        let mut s = raw.trim().to_string();
        if s.is_empty() {
            return None;
        }
        while s.starts_with('(') && s.ends_with(')') && s.len() >= 2 && paren_balanced(&s[1..s.len() - 1]) {
            s = s[1..s.len() - 1].trim().to_string();
        }
        if s.starts_with('"') && s.ends_with('"') && s.len() >= 2 {
            return Some(ExprRes::Str(unquote(&s)));
        }
        if s.eq_ignore_ascii_case("true") {
            return Some(ExprRes::Bool(true));
        }
        if s.eq_ignore_ascii_case("false") {
            return Some(ExprRes::Bool(false));
        }
        if let Ok(n) = s.parse::<i32>() {
            return Some(ExprRes::Num(n));
        }

        let concat = split_top_level_concat(&s);
        if concat.len() > 1 {
            let mut out = String::new();
            for p in concat {
                match eval_expr(&p, stmt, ctx)? {
                    ExprRes::Str(sv) => out.push_str(&sv),
                    ExprRes::Num(nv) => out.push_str(&nv.to_string()),
                    ExprRes::Bool(bv) => out.push_str(&bv.to_string()),
                    _ => return None,
                }
            }
            return Some(ExprRes::Str(out));
        }

        // func(...)
        static RE_FN: OnceLock<Regex> = OnceLock::new();
        if let Ok(Some(caps)) = rx_cache(&RE_FN, r"^([A-Za-z_]\w*)\s*\((.*)\)$").captures(&s) {
            let mname = caps.get(1).unwrap().as_str();
            let arg_txt = caps.get(2).map_or("", |m| m.as_str());
            return eval_call(None, mname, arg_txt, stmt, ctx);
        }

        // obj.method(...)
        static RE_M: OnceLock<Regex> = OnceLock::new();
        if let Ok(Some(caps)) = rx_cache(&RE_M, r"^([A-Za-z_]\w*)\.([A-Za-z_]\w*)\s*\((.*)\)$").captures(&s) {
            let oname = caps.get(1).unwrap().as_str().to_lowercase();
            let mname = caps.get(2).unwrap().as_str();
            let arg_txt = caps.get(3).map_or("", |m| m.as_str());
            if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                return eval_call(Some(ObjRef::Region(idx)), mname, arg_txt, stmt, ctx);
            }
            if let Some(&idx) = ctx.env_item.get(&oname) {
                return eval_call(Some(ObjRef::Item(idx)), mname, arg_txt, stmt, ctx);
            }
            if mname.eq_ignore_ascii_case("createparser") {
                return eval_call(None, mname, arg_txt, stmt, ctx);
            }
            ctx.errors.push(ParseError {
                line: stmt.line,
                text: stmt.text.clone(),
                reason: format!("未知对象 {}", caps.get(1).unwrap().as_str()),
            });
            return None;
        }

        // obj.prop
        static RE_P: OnceLock<Regex> = OnceLock::new();
        if let Ok(Some(caps)) = rx_cache(&RE_P, r"^([A-Za-z_]\w*)\.([A-Za-z_]\w*)$").captures(&s) {
            let oname = caps.get(1).unwrap().as_str().to_lowercase();
            let pname = caps.get(2).unwrap().as_str();
            if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                if pname.eq_ignore_ascii_case("defaultregion") && ctx.arena[idx].is_parser {
                    return Some(ExprRes::Region(idx));
                }
            }
            ctx.errors.push(ParseError {
                line: stmt.line,
                text: stmt.text.clone(),
                reason: format!("未支持的属性 {}", pname),
            });
            return None;
        }

        // ident
        if s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            let key = s.to_lowercase();
            if let Some(v) = ctx.env_vals.get(&key).cloned() {
                return Some(match v {
                    Val::Num(n) => ExprRes::Num(n),
                    Val::Str(sv) => ExprRes::Str(sv),
                    Val::Bool(bv) => ExprRes::Bool(bv),
                    Val::Node(idx) => ExprRes::Region(idx),
                    Val::None => ExprRes::Void,
                });
            }
            if let Some(&idx) = ctx.env_item.get(&key) {
                return Some(ExprRes::Item(idx));
            }
            if let Some(&idx) = ctx.env_word.get(&key) {
                return Some(ExprRes::Word(idx));
            }
            ctx.errors.push(ParseError {
                line: stmt.line,
                text: stmt.text.clone(),
                reason: format!("未定义标识符 {}", s),
            });
            return None;
        }

        ctx.errors.push(ParseError {
            line: stmt.line,
            text: stmt.text.clone(),
            reason: format!("无法求值的表达式：{}", s.chars().take(60).collect::<String>()),
        });
        None
    }

    #[derive(Clone, Copy)]
    enum ObjRef {
        Region(usize),
        Item(usize),
    }

    fn eval_call(
        obj: Option<ObjRef>,
        method: &str,
        arg_text: &str,
        stmt: &Stmt,
        ctx: &mut Ctx<'_>,
    ) -> Option<ExprRes> {
        let raw_args = split_args(arg_text);
        let mut args = Vec::with_capacity(raw_args.len());
        for a in raw_args {
            args.push(eval_expr(&a, stmt, ctx));
        }
        let num = |i: usize, d: i32| -> i32 {
            match args.get(i).and_then(|x| x.as_ref()) {
                Some(ExprRes::Num(n)) => *n,
                _ => d,
            }
        };
        let str_arg = |i: usize, d: &str| -> String {
            match args.get(i).and_then(|x| x.as_ref()) {
                Some(ExprRes::Str(s)) => s.clone(),
                _ => d.to_string(),
            }
        };
        let bool_arg = |i: usize, d: bool| -> bool {
            match args.get(i).and_then(|x| x.as_ref()) {
                Some(ExprRes::Bool(b)) => *b,
                _ => d,
            }
        };

        let m = method.to_lowercase();
        let Some(obj_ref) = obj else {
            if m == "createparser" {
                let idx = ctx.arena.len();
                ctx.arena.push(RegionNode::new_parser());
                if ctx.root_idx.is_none() {
                    *ctx.root_idx = Some(idx);
                }
                return Some(ExprRes::Region(idx));
            }
            ctx.errors.push(ParseError {
                line: stmt.line,
                text: stmt.text.clone(),
                reason: format!("未支持的全局函数 {}", method),
            });
            return None;
        };

        match m.as_str() {
            "createitem" => {
                let color = num(0, 0);
                let pat = str_arg(1, "");
                let (ok, source, notes) = compile_pattern(&pat);
                let item = if ok {
                    if !notes.is_empty() {
                        ctx.notes.push(ParseError {
                            line: stmt.line,
                            text: stmt.text.chars().take(90).collect(),
                            reason: notes.join("；"),
                        });
                    }
                    ItemRule {
                        color,
                        pattern: source,
                        captures: Vec::new(),
                        dead: false,
                    }
                } else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text: stmt.text.clone(),
                        reason: format!("无效正则：{}", source.chars().take(80).collect::<String>()),
                    });
                    ItemRule {
                        color,
                        pattern: DEAD_PATTERN.into(),
                        captures: Vec::new(),
                        dead: true,
                    }
                };
                let idx = ctx.item_arena.len();
                ctx.item_arena.push(item);
                Some(ExprRes::Item(idx))
            }
            "createword" => {
                let color = num(0, 0);
                let list = str_arg(1, "");
                let idx = ctx.word_arena.len();
                ctx.word_arena.push(make_word(color, &list));
                Some(ExprRes::Word(idx))
            }
            "createregion" => {
                let color = num(0, 0);
                let start_raw = str_arg(1, "");
                let end = to_regexp_source(&str_arg(2, ""));
                let (ok, source, notes) = compile_pattern(&start_raw);
                let reg = if ok {
                    if !notes.is_empty() {
                        ctx.notes.push(ParseError {
                            line: stmt.line,
                            text: stmt.text.chars().take(90).collect(),
                            reason: notes.join("；"),
                        });
                    }
                    let multiline = end.trim() != "$";
                    RegionNode::new_region(color, source, end, multiline)
                } else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text: stmt.text.clone(),
                        reason: format!("无效起始正则：{}", source.chars().take(80).collect::<String>()),
                    });
                    let mut dead = RegionNode::new_region(color, DEAD_PATTERN.into(), "$".into(), false);
                    dead.dead = true;
                    dead
                };
                let idx = ctx.arena.len();
                ctx.arena.push(reg);
                Some(ExprRes::Region(idx))
            }
            "createstringregion" => {
                let color = num(0, 0);
                let quote = str_arg(1, "\"");
                let esc = str_arg(2, "\\");
                let multi = bool_arg(3, false);
                let q_esc = escape_regex_literal(&quote);
                let start_re = if esc.is_empty() {
                    q_esc.clone()
                } else {
                    format!("(?:{})?{}", escape_regex_literal(&esc), q_esc)
                };
                let end_re = format!(r"(?<!\\){}", q_esc);
                let idx = ctx.arena.len();
                ctx.arena.push(RegionNode::new_region(color, start_re, end_re, multi));
                Some(ExprRes::Region(idx))
            }
            "addregion" => {
                if let (ObjRef::Region(host), Some(ExprRes::Region(child))) = (obj_ref, args.first().and_then(|x| x.as_ref())) {
                    let cloned = ctx.arena[*child].clone();
                    ctx.arena[host].regions.push(cloned);
                }
                Some(ExprRes::Void)
            }
            "additem" => {
                if let (ObjRef::Region(host), Some(ExprRes::Item(child))) = (obj_ref, args.first().and_then(|x| x.as_ref())) {
                    let item = ctx.item_arena[*child].clone();
                    ctx.arena[host].items.push(item);
                }
                Some(ExprRes::Void)
            }
            "addword" => {
                if let (ObjRef::Region(host), Some(ExprRes::Word(child))) = (obj_ref, args.first().and_then(|x| x.as_ref())) {
                    let w = ctx.word_arena[*child].clone();
                    ctx.arena[host].words.push(w);
                }
                Some(ExprRes::Void)
            }
            "addwordfromfile" => {
                let target_idx = match args.first().and_then(|x| x.as_ref()) {
                    Some(ExprRes::Region(idx)) => Some(*idx),
                    _ => match obj_ref {
                        ObjRef::Region(idx) => Some(idx),
                        _ => None,
                    },
                };
                let file = str_arg(1, "");
                let base = file.rsplit(['/', '\\']).next().unwrap_or("").to_lowercase();
                let Some(text) = ctx.lower_files.get(&base).copied() else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text: stmt.text.clone(),
                        reason: format!("AddWordFromFile 找不到 {}", base),
                    });
                    return Some(ExprRes::Void);
                };
                if let Some(host) = target_idx {
                    let host_color = ctx.arena[host].color;
                    for (color, words) in parse_kwd(text) {
                        if words.is_empty() {
                            continue;
                        }
                        let c = if color >= 0 { color } else { host_color.max(0) };
                        ctx.arena[host].words.push(make_word(c, &words.join(" ")));
                    }
                }
                Some(ExprRes::Void)
            }
            "capture" => {
                if let ObjRef::Item(idx) = obj_ref {
                    let group = num(0, 1).max(0) as usize;
                    let color = num(1, 0);
                    ctx.item_arena[idx].captures.push(CaptureRule { group, color });
                } else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text: stmt.text.clone(),
                        reason: "Capture 只能用在条目上".into(),
                    });
                }
                Some(ExprRes::Void)
            }
            "setpairs" => {
                if let ObjRef::Region(host) = obj_ref {
                    ctx.arena[host].meta.insert("pairs".into(), str_arg(0, ""));
                }
                Some(ExprRes::Void)
            }
            "commentline" => {
                if let ObjRef::Region(host) = obj_ref {
                    ctx.arena[host].meta.insert("commentLine".into(), str_arg(0, ""));
                }
                Some(ExprRes::Void)
            }
            "commentblock" => {
                if let ObjRef::Region(host) = obj_ref {
                    ctx.arena[host].meta.insert("commentBlockStart".into(), str_arg(0, ""));
                    ctx.arena[host].meta.insert("commentBlockEnd".into(), str_arg(1, ""));
                }
                Some(ExprRes::Void)
            }
            "foldtext" => {
                if let ObjRef::Region(host) = obj_ref {
                    let s = str_arg(0, "");
                    let e = str_arg(2, "");
                    if !s.is_empty() {
                        ctx.arena[host].fold_start = Some(s);
                    }
                    if !e.is_empty() {
                        ctx.arena[host].fold_end = Some(e);
                    }
                }
                Some(ExprRes::Void)
            }
            "unfoldtext" => {
                if let ObjRef::Region(host) = obj_ref {
                    let s = str_arg(0, "");
                    if !s.is_empty() {
                        ctx.arena[host].unfold_start = Some(s);
                    }
                }
                Some(ExprRes::Void)
            }
            "indenttext" => {
                if let ObjRef::Region(host) = obj_ref {
                    let s = str_arg(0, "");
                    if !s.is_empty() {
                        ctx.arena[host].indent_start = Some(s);
                    }
                }
                Some(ExprRes::Void)
            }
            "unindenttext" => Some(ExprRes::Void),
            "copyregion" => {
                if let Some(ExprRes::Region(child)) = args.first().and_then(|x| x.as_ref()) {
                    let cloned = ctx.arena[*child].clone();
                    let idx = ctx.arena.len();
                    ctx.arena.push(cloned);
                    Some(ExprRes::Region(idx))
                } else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text: stmt.text.clone(),
                        reason: "CopyRegion 需要一个区域参数".into(),
                    });
                    None
                }
            }
            "foldanytext" => {
                if let ObjRef::Region(host) = obj_ref {
                    let level = num(0, 0).max(0) as usize;
                    let pat = str_arg(1, "");
                    if !pat.is_empty() {
                        ctx.arena[host].fold_any_texts.push((level, pat));
                    }
                }
                Some(ExprRes::Void)
            }
            "addsnippet" | "addcalltip" | "setwordchars" | "setcase" | "addautocaseword" => {
                Some(ExprRes::Void)
            }
            _ => {
                ctx.errors.push(ParseError {
                    line: stmt.line,
                    text: stmt.text.clone(),
                    reason: format!("未支持的方法 {}", method),
                });
                None
            }
        }
    }

    fn run(
        src: &str,
        file_name: &str,
        depth: usize,
        seen: &mut HashSet<String>,
        procs: &mut HashMap<String, Vec<Stmt>>,
        ctx: &mut Ctx<'_>,
    ) {
        if depth > 8 || !seen.insert(file_name.to_lowercase()) {
            return;
        }
        let statements = split_statements(src);
        let re_sub_head = Regex::new(r"(?i)^(?:Sub|Function)\s+([A-Za-z_]\w*)\s*(?:\([\s\S]*\))?$").unwrap();
        let re_sub_end = Regex::new(r"(?i)^(?:End\s+)?(?:Sub|Function)$").unwrap();
        let re_call_prefix = Regex::new(r"(?i)^Call\s+(?=[A-Za-z_])").unwrap();
        let re_include = Regex::new(r#"(?i)^(?:[A-Za-z_]\w*\.)?Include\s*\(\s*"([^"]*)"\s*\)$"#).unwrap();
        let re_const = Regex::new(r"(?is)^Const\s+([A-Za-z_]\w*)\s*=\s*(.+)$").unwrap();
        let re_set = Regex::new(r"(?is)^Set\s+([A-Za-z_]\w*)\s*=\s*(.+)$").unwrap();
        let re_assign = Regex::new(r"(?s)^([A-Za-z_]\w*)\s*=\s*(.+)$").unwrap();
        let re_prop_assign = Regex::new(r"(?s)^([A-Za-z_]\w*)\.([A-Za-z_]\w*)\s*=\s*(.+)$").unwrap();
        let re_method_stmt = Regex::new(r"(?s)^([A-Za-z_]\w*)\.([A-Za-z_]\w*)\s*(?:\((.*)\)|\s+(.+))?$").unwrap();

        // 预先登记过程（nsis 过程定义在调用之后）
        let mut n = 0;
        while n < statements.len() {
            if let Ok(Some(caps)) = re_sub_head.captures(&statements[n].text) {
                let pname = caps.get(1).unwrap().as_str().to_lowercase();
                let mut body = Vec::new();
                let mut k = n + 1;
                while k < statements.len() {
                    if re_sub_end.is_match(&statements[k].text).unwrap_or(false) {
                        break;
                    }
                    body.push(statements[k].clone());
                    k += 1;
                }
                procs.insert(pname, body);
                n = k + 1;
                continue;
            }
            n += 1;
        }

        let mut i = 0;
        while i < statements.len() {
            let stmt = &statements[i];
            let text = re_call_prefix.replace(&stmt.text, "").into_owned();

            if re_sub_head.is_match(&text).unwrap_or(false) {
                let mut k = i + 1;
                while k < statements.len() {
                    if re_sub_end.is_match(&statements[k].text).unwrap_or(false) {
                        break;
                    }
                    k += 1;
                }
                i = k + 1;
                continue;
            }
            if re_sub_end.is_match(&text).unwrap_or(false) {
                i += 1;
                continue;
            }

            if let Ok(Some(caps)) = re_include.captures(&text) {
                let target = caps
                    .get(1)
                    .unwrap()
                    .as_str()
                    .trim_start_matches("./")
                    .trim_start_matches(".\\")
                    .trim_start_matches('/')
                    .trim_start_matches('\\')
                    .to_string();
                let key = target.to_lowercase();
                if let Some(&next) = ctx.lower_files.get(&key) {
                    run(next, &target, depth + 1, seen, procs, ctx);
                } else {
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text,
                        reason: format!("Include 找不到 {}", target),
                    });
                }
                i += 1;
                continue;
            }

            if let Ok(Some(caps)) = re_const.captures(&text) {
                let name = caps.get(1).unwrap().as_str();
                let expr = strip_trailing_comment(caps.get(2).unwrap().as_str());
                if let Some(val) = eval_expr(expr, stmt, ctx) {
                    let key = name.to_lowercase();
                    match val {
                        ExprRes::Num(nv) => {
                            ctx.env_vals.insert(key, Val::Num(nv));
                            if name.len() >= 6 && name[..6].eq_ignore_ascii_case("COLOR_") {
                                // 保留 const.mac 中首个标准颜色名（如 WORD1=16 / HIGHLIGHT2=21），
                                // 防止后方别名（如 CLASS=16 / LABEL=21）将其覆盖导致主题查不到颜色。
                                ctx.color_table.entry(nv).or_insert_with(|| name[6..].to_string());
                            }
                        }
                        ExprRes::Str(sv) => {
                            ctx.env_vals.insert(key, Val::Str(sv));
                        }
                        _ => {}
                    }
                }
                i += 1;
                continue;
            }

            if let Ok(Some(caps)) = re_set.captures(&text) {
                let key = caps.get(1).unwrap().as_str().to_lowercase();
                let expr = caps.get(2).unwrap().as_str();
                match eval_expr(expr, stmt, ctx) {
                    Some(ExprRes::Region(idx)) => {
                        ctx.env_vals.insert(key, Val::Node(idx));
                    }
                    Some(ExprRes::Item(idx)) => {
                        ctx.env_item.insert(key, idx);
                    }
                    Some(ExprRes::Word(idx)) => {
                        ctx.env_word.insert(key, idx);
                    }
                    Some(ExprRes::Num(nv)) => {
                        ctx.env_vals.insert(key, Val::Num(nv));
                    }
                    Some(ExprRes::Str(sv)) => {
                        ctx.env_vals.insert(key, Val::Str(sv));
                    }
                    _ => {
                        let dead = ctx.item_arena.len();
                        ctx.item_arena.push(ItemRule {
                            color: 0,
                            pattern: DEAD_PATTERN.into(),
                            captures: Vec::new(),
                            dead: true,
                        });
                        ctx.env_item.insert(key, dead);
                    }
                }
                i += 1;
                continue;
            }

            if let Ok(Some(caps)) = re_assign.captures(&text) {
                let key = caps.get(1).unwrap().as_str().to_lowercase();
                let expr = caps.get(2).unwrap().as_str();
                match eval_expr(expr, stmt, ctx) {
                    Some(ExprRes::Region(idx)) => {
                        ctx.env_vals.insert(key, Val::Node(idx));
                    }
                    Some(ExprRes::Item(idx)) => {
                        ctx.env_item.insert(key, idx);
                    }
                    Some(ExprRes::Word(idx)) => {
                        ctx.env_word.insert(key, idx);
                    }
                    Some(ExprRes::Num(nv)) => {
                        ctx.env_vals.insert(key, Val::Num(nv));
                    }
                    Some(ExprRes::Str(sv)) => {
                        ctx.env_vals.insert(key, Val::Str(sv));
                    }
                    _ => {}
                }
                i += 1;
                continue;
            }

            if let Ok(Some(caps)) = re_prop_assign.captures(&text) {
                let oname = caps.get(1).unwrap().as_str().to_lowercase();
                let pname = caps.get(2).unwrap().as_str().to_lowercase();
                let expr = caps.get(3).unwrap().as_str();
                if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                    if let Some(val) = eval_expr(expr, stmt, ctx) {
                        let s = match val {
                            ExprRes::Str(sv) => sv,
                            ExprRes::Num(nv) => nv.to_string(),
                            ExprRes::Bool(bv) => bv.to_string(),
                            _ => String::new(),
                        };
                        ctx.arena[idx].meta.insert(pname, s);
                    }
                }
                i += 1;
                continue;
            }

            if text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                if let Some(body) = procs.get(&text.to_lowercase()).cloned() {
                    for s2 in &body {
                        let s2t = re_call_prefix.replace(&s2.text, "").into_owned();
                        if let Ok(Some(caps)) = re_prop_assign.captures(&s2t) {
                            let oname = caps.get(1).unwrap().as_str().to_lowercase();
                            let pname = caps.get(2).unwrap().as_str().to_lowercase();
                            let expr = caps.get(3).unwrap().as_str();
                            if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                                if let Some(ExprRes::Str(sv)) = eval_expr(expr, s2, ctx) {
                                    ctx.arena[idx].meta.insert(pname, sv);
                                }
                            }
                            continue;
                        }
                        if let Ok(Some(caps)) = re_method_stmt.captures(&s2t) {
                            let oname = caps.get(1).unwrap().as_str().to_lowercase();
                            let mname = caps.get(2).unwrap().as_str();
                            let arg_txt = caps.get(3).or(caps.get(4)).map_or("", |m| m.as_str());
                            if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                                eval_call(Some(ObjRef::Region(idx)), mname, arg_txt, s2, ctx);
                            } else if let Some(&idx) = ctx.env_item.get(&oname) {
                                eval_call(Some(ObjRef::Item(idx)), mname, arg_txt, s2, ctx);
                            }
                        }
                    }
                    i += 1;
                    continue;
                }
            }

            if let Ok(Some(caps)) = re_method_stmt.captures(&text) {
                let oname = caps.get(1).unwrap().as_str().to_lowercase();
                let mname = caps.get(2).unwrap().as_str();
                let arg_txt = caps.get(3).or(caps.get(4)).map_or("", |m| m.as_str());
                if let Some(Val::Node(idx)) = ctx.env_vals.get(&oname).cloned() {
                    eval_call(Some(ObjRef::Region(idx)), mname, arg_txt, stmt, ctx);
                } else if let Some(&idx) = ctx.env_item.get(&oname) {
                    eval_call(Some(ObjRef::Item(idx)), mname, arg_txt, stmt, ctx);
                } else {
                    let reason = format!("未知对象 {}", caps.get(1).unwrap().as_str());
                    ctx.errors.push(ParseError {
                        line: stmt.line,
                        text,
                        reason,
                    });
                }
                i += 1;
                continue;
            }

            ctx.errors.push(ParseError {
                line: stmt.line,
                text: text.chars().take(90).collect(),
                reason: "未识别的语句形态".into(),
            });
            i += 1;
        }
    }

    let mut ctx = Ctx {
        arena: &mut arena,
        item_arena: &mut item_arena,
        word_arena: &mut word_arena,
        env_vals: &mut env_vals,
        env_item: &mut env_item,
        env_word: &mut env_word,
        color_table: &mut color_table,
        errors: &mut errors,
        notes: &mut notes,
        lower_files: &lower_files,
        root_idx: &mut root_idx,
    };

    run(source, entry_file, 0, &mut seen, &mut procs, &mut ctx);

    let root = root_idx
        .map(|idx| arena[idx].clone())
        .unwrap_or_else(RegionNode::new_parser);

    fn count_rules(node: &RegionNode) -> (usize, usize, usize) {
        let mut r = 0;
        let mut it = node.items.len();
        let mut w = node.words.len();
        for ch in &node.regions {
            r += 1;
            let (cr, ci, cw) = count_rules(ch);
            r += cr;
            it += ci;
            w += cw;
        }
        (r, it, w)
    }
    let (region_count, item_count, word_count) = count_rules(&root);

    InterpretResult {
        root,
        errors,
        notes,
        color_table,
        region_count,
        item_count,
        word_count,
    }
}
