// 用解释出来的规则树做逐行高亮（移植自 js/core/highlight.mjs）
// 规则优先级：当前区域结束符 → 子区域开始 → 子条目 → 关键字 → 纯文本

use fancy_regex::Regex;
use std::collections::HashMap;

use crate::mac::{CaptureRule, RegionNode};

#[derive(Clone, Debug)]
pub struct Span {
    pub start: usize, // 字节偏移（UTF-8）
    pub end: usize,
    pub color: i32,
}

#[derive(Clone)]
struct CompiledItem {
    color: i32,
    re: Option<Regex>,
    captures: Vec<CaptureRule>,
}

#[derive(Clone)]
pub struct CompiledRegion {
    pub color: i32,
    start_re: Option<Regex>,
    end_re: Option<Regex>,
    pub multiline: bool,
    items: Vec<CompiledItem>,
    regions: Vec<CompiledRegion>,
    word_map: HashMap<String, i32>,
}

fn rx_sticky(source: &str) -> Option<Regex> {
    if source.is_empty() {
        return None;
    }
    let anchored = format!(r"\G(?:{})", source);
    Regex::new(&anchored).ok()
}

pub fn compile(root: &RegionNode) -> CompiledRegion {
    let mut word_map = HashMap::new();
    for w in &root.words {
        for word in &w.words {
            word_map.insert(word.clone(), w.color);
        }
    }
    let items = root
        .items
        .iter()
        .map(|it| CompiledItem {
            color: it.color,
            re: if it.dead { None } else { rx_sticky(&it.pattern) },
            captures: it.captures.clone(),
        })
        .collect();
    let regions = root.regions.iter().map(compile).collect();
    CompiledRegion {
        color: root.color,
        start_re: if root.dead { None } else { rx_sticky(&root.start) },
        end_re: if root.dead { None } else { rx_sticky(&root.end) },
        multiline: root.multiline,
        items,
        regions,
        word_map,
    }
}

fn is_word_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_' || ch == '$' || ch >= '\u{00c0}'
}

fn is_word_tail(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' || ch >= '\u{00c0}'
}

fn find_sticky(re: &Regex, line: &str, pos: usize) -> Option<(usize, usize)> {
    let m = re.find_from_pos(line, pos).ok()??;
    if m.start() == pos && m.end() > pos {
        Some((m.start(), m.end()))
    } else {
        None
    }
}

fn find_sticky_zero_ok(re: &Regex, line: &str, pos: usize) -> Option<(usize, usize)> {
    let m = re.find_from_pos(line, pos).ok()??;
    if m.start() == pos {
        Some((m.start(), m.end()))
    } else {
        None
    }
}

pub fn tokenize_line<'a>(
    line: &str,
    stack: &mut Vec<&'a CompiledRegion>,
    root: &'a CompiledRegion,
) -> Vec<Span> {
    let mut spans = Vec::new();
    let len = line.len();
    let mut i = 0;
    let mut cur_color = stack.last().map_or(-1, |r| r.color);
    let mut cur_start = 0;

    let set_color = |c: i32,
                     at: usize,
                     cur_color: &mut i32,
                     cur_start: &mut usize,
                     spans: &mut Vec<Span>| {
        if c == *cur_color {
            return;
        }
        if *cur_color >= 0 && at > *cur_start {
            spans.push(Span {
                start: *cur_start,
                end: at,
                color: *cur_color,
            });
        }
        *cur_color = c;
        *cur_start = at;
    };

    while i < len {
        let here: &CompiledRegion = stack.last().copied().unwrap_or(root);
        let mut handled = false;

        if !stack.is_empty() {
            if let Some(ref end_re) = here.end_re {
                if let Some((_, end_at)) = find_sticky(end_re, line, i) {
                    i = end_at;
                    stack.pop();
                    let nc = stack.last().map_or(-1, |r| r.color);
                    set_color(nc, i, &mut cur_color, &mut cur_start, &mut spans);
                    continue;
                }
            }
        }

        for r in &here.regions {
            let Some(ref start_re) = r.start_re else {
                continue;
            };
            let Some((start_at, m_end)) = find_sticky(start_re, line, i) else {
                continue;
            };
            if r.multiline {
                set_color(r.color, start_at, &mut cur_color, &mut cur_start, &mut spans);
                i = m_end;
                stack.push(r);
            } else {
                let mut end_at = len;
                if let Some(ref er) = r.end_re {
                    if let Ok(Some(m)) = er.find_from_pos(line, m_end) {
                        if m.end() > m.start() {
                            end_at = m.end();
                        }
                    }
                }
                set_color(r.color, start_at, &mut cur_color, &mut cur_start, &mut spans);
                i = end_at;
                let restore = if stack.is_empty() { -1 } else { here.color };
                set_color(restore, i, &mut cur_color, &mut cur_start, &mut spans);
            }
            handled = true;
            break;
        }
        if handled {
            continue;
        }

        for it in &here.items {
            let Some(ref re) = it.re else {
                continue;
            };
            if it.captures.is_empty() {
                if let Some((start_at, end_at)) = find_sticky(re, line, i) {
                    set_color(it.color, start_at, &mut cur_color, &mut cur_start, &mut spans);
                    i = end_at;
                    set_color(here.color, i, &mut cur_color, &mut cur_start, &mut spans);
                    handled = true;
                    break;
                }
            } else if let Ok(Some(caps)) = re.captures_from_pos(line, i) {
                if let Some(m0) = caps.get(0) {
                    if m0.start() == i && m0.end() > i {
                        let start_at = m0.start();
                        let end_at = m0.end();
                        let mut ordered: Vec<(usize, usize, i32)> = it
                            .captures
                            .iter()
                            .filter_map(|c| {
                                let g = caps.get(c.group)?;
                                if g.start() >= start_at && g.end() <= end_at {
                                    Some((g.start(), g.end(), c.color))
                                } else {
                                    None
                                }
                            })
                            .collect();
                        ordered.sort_by_key(|x| x.0);
                        let mut cursor = start_at;
                        for (gs, ge, gc) in ordered {
                            if gs > cursor {
                                set_color(it.color, cursor, &mut cur_color, &mut cur_start, &mut spans);
                            }
                            set_color(gc, gs, &mut cur_color, &mut cur_start, &mut spans);
                            cursor = ge;
                        }
                        if cursor < end_at {
                            set_color(it.color, cursor, &mut cur_color, &mut cur_start, &mut spans);
                        }
                        i = end_at;
                        set_color(here.color, i, &mut cur_color, &mut cur_start, &mut spans);
                        handled = true;
                        break;
                    }
                }
            }
        }
        if handled {
            continue;
        }

        let ch = line[i..].chars().next().unwrap();
        let prev_is_tail = if i == 0 {
            false
        } else {
            line[..i].chars().next_back().map_or(false, is_word_tail)
        };
        if is_word_start(ch) && !prev_is_tail {
            let mut wend = i + ch.len_utf8();
            while wend < len {
                let nch = line[wend..].chars().next().unwrap();
                if is_word_tail(nch) {
                    wend += nch.len_utf8();
                } else {
                    break;
                }
            }
            let word = &line[i..wend];
            if let Some(&color) = here.word_map.get(&word.to_lowercase()) {
                set_color(color, i, &mut cur_color, &mut cur_start, &mut spans);
                i = wend;
                set_color(here.color, i, &mut cur_color, &mut cur_start, &mut spans);
                continue;
            }
        }

        set_color(here.color, i, &mut cur_color, &mut cur_start, &mut spans);
        i += ch.len_utf8();
    }

    while let Some(&top) = stack.last() {
        let Some(ref er) = top.end_re else {
            break;
        };
        if let Some((s, e)) = find_sticky_zero_ok(er, line, len) {
            if s == e {
                stack.pop();
                continue;
            }
        }
        break;
    }

    if cur_color >= 0 && len > cur_start {
        spans.push(Span {
            start: cur_start,
            end: len,
            color: cur_color,
        });
    }
    spans
}

pub fn highlight_lines(lines: &[String], root: &CompiledRegion, max_lines: usize) -> Vec<Vec<Span>> {
    let mut stack = Vec::new();
    let limit = lines.len().min(max_lines);
    let mut out = Vec::with_capacity(lines.len());
    for (idx, line) in lines.iter().enumerate() {
        if idx >= limit {
            out.push(Vec::new());
        } else {
            out.push(tokenize_line(line, &mut stack, root));
        }
    }
    out
}
