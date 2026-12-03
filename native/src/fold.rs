// 折叠区间计算：优先用语法文件自己声明的规则，没声明就按缩进兜底。

use fancy_regex::Regex;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug, Default)]
pub struct FoldMeta {
    pub fold_start: Option<String>,
    pub fold_end: Option<String>,
    pub indent_start: Option<String>,
    pub folding_method: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FoldRegion {
    pub start: usize,
    pub end: usize,
}

fn to_re(src: Option<&str>) -> Option<Regex> {
    let s = src?.trim();
    if s.is_empty() {
        return None;
    }
    Regex::new(s).ok()
}

fn indent_cols(line: &str, tab_size: usize) -> usize {
    let mut n = 0;
    for ch in line.chars() {
        match ch {
            ' ' => n += 1,
            '\t' => n += tab_size - (n % tab_size),
            _ => break,
        }
    }
    n
}

fn indent_end(lines: &[String], i: usize, indents: &[usize]) -> usize {
    let base = indents[i];
    let mut end = i;
    for k in (i + 1)..lines.len() {
        if lines[k].trim().is_empty() {
            continue;
        }
        if indents[k] > base {
            end = k;
        } else {
            break;
        }
    }
    end
}

fn pair_regions(
    lines: &[String],
    start_re: Option<&Regex>,
    end_re: Option<&Regex>,
    tab_size: usize,
) -> Vec<FoldRegion> {
    let mut out = Vec::new();
    let mut stack = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let closes = end_re.map_or(false, |re| re.is_match(line).unwrap_or(false));
        if closes {
            if let Some(s) = stack.pop() {
                if i > s {
                    out.push(FoldRegion { start: s, end: i });
                }
            }
        }
        if start_re.map_or(false, |re| re.is_match(line).unwrap_or(false)) && !closes {
            stack.push(i);
        }
    }
    if !stack.is_empty() {
        let indents: Vec<usize> = lines.iter().map(|l| indent_cols(l, tab_size)).collect();
        for s in stack {
            let e = indent_end(lines, s, &indents);
            if e > s {
                out.push(FoldRegion { start: s, end: e });
            }
        }
    }
    out
}

fn indent_regions(lines: &[String], tab_size: usize, start_re: Option<&Regex>) -> Vec<FoldRegion> {
    let indents: Vec<usize> = lines.iter().map(|l| indent_cols(l, tab_size)).collect();
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        if let Some(re) = start_re {
            if !re.is_match(line).unwrap_or(false) {
                continue;
            }
        }
        let end = indent_end(lines, i, &indents);
        if end > i {
            out.push(FoldRegion { start: i, end });
        }
    }
    out
}

pub fn fold_regions(lines: &[String], metas: &[FoldMeta], tab_size: usize) -> Vec<FoldRegion> {
    if lines.len() < 2 {
        return Vec::new();
    }
    let mut regions = Vec::new();
    let mut used_decl = false;
    for m in metas {
        let fold_start = to_re(m.fold_start.as_deref());
        let fold_end = to_re(m.fold_end.as_deref());
        let indent_start = to_re(m.indent_start.as_deref());
        let method_indent = m.folding_method.eq_ignore_ascii_case("indent");
        if fold_start.is_none() && indent_start.is_none() && !method_indent {
            continue;
        }
        let got = if fold_start.is_some() {
            pair_regions(lines, fold_start.as_ref(), fold_end.as_ref(), tab_size)
        } else {
            indent_regions(lines, tab_size, indent_start.as_ref())
        };
        if !got.is_empty() {
            regions = got;
            used_decl = true;
            break;
        }
    }
    if !used_decl {
        regions = indent_regions(lines, tab_size, None);
    }
    regions.sort_by(|a, b| a.start.cmp(&b.start).then_with(|| b.end.cmp(&a.end)));
    regions
}

pub struct VisibleRows {
    pub rows: Vec<usize>,
    pub by_start: HashMap<usize, FoldRegion>,
}

pub fn visible_rows(
    line_count: usize,
    regions: &[FoldRegion],
    collapsed: &HashSet<usize>,
) -> VisibleRows {
    let mut by_start = HashMap::new();
    for &r in regions {
        by_start.entry(r.start).or_insert(r);
    }
    let mut skip = HashMap::new();
    for &s in collapsed {
        if let Some(&r) = by_start.get(&s) {
            skip.insert(r.start, r.end);
        }
    }
    let mut rows = Vec::with_capacity(line_count);
    let mut i = 0;
    while i < line_count {
        rows.push(i);
        i = match skip.get(&i) {
            Some(&end) => end + 1,
            None => i + 1,
        };
    }
    VisibleRows { rows, by_start }
}
