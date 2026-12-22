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
    // 在行首优先检测零宽结束正则（如 GFM 表格 ^(?![ \t]*\|)、引用 ^$、缩进代码块），
    // 确保离开对应区块后的第一行立刻退栈，不把后文标题与列表吞掉。
    while let Some(&top) = stack.last() {
        if let Some(ref er) = top.end_re {
            if let Some((s, e)) = find_sticky_zero_ok(er, line, 0) {
                if s == 0 && e == 0 {
                    stack.pop();
                    continue;
                }
            }
        }
        break;
    }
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
                    // 粗体/粗斜体/斜体（COLOR_HIGHLIGHT2/3/4）内部嵌套 `行内代码` 时，
                    // 将成对反引号片段透出为 COLOR_COMMENT1 (1)，保留前后橙底白字。
                    let slice = &line[start_at..end_at];
                    if matches!(it.color, 21 | 22 | 23) && slice.contains('`') {
                        let mut seg = 0usize;
                        while seg < slice.len() {
                            if let Some(rel_open) = slice[seg..].find('`') {
                                let open_pos = seg + rel_open;
                                if let Some(rel_close) = slice[open_pos + 1..].find('`') {
                                    let close_end = open_pos + 1 + rel_close + 1;
                                    if open_pos > seg {
                                        set_color(it.color, start_at + seg, &mut cur_color, &mut cur_start, &mut spans);
                                    }
                                    set_color(1, start_at + open_pos, &mut cur_color, &mut cur_start, &mut spans);
                                    set_color(it.color, start_at + close_end, &mut cur_color, &mut cur_start, &mut spans);
                                    seg = close_end;
                                    continue;
                                }
                            }
                            break;
                        }
                        if seg == 0 {
                            set_color(it.color, start_at, &mut cur_color, &mut cur_start, &mut spans);
                        }
                    } else {
                        set_color(it.color, start_at, &mut cur_color, &mut cur_start, &mut spans);
                    }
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
                        let max_cap_end = ordered.iter().map(|x| x.1).max().unwrap_or(start_at);
                        let mut cursor = start_at;
                        for (gs, ge, gc) in ordered {
                            if gs > cursor {
                                set_color(it.color, cursor, &mut cur_color, &mut cur_start, &mut spans);
                            }
                            set_color(gc, gs, &mut cur_color, &mut cur_start, &mut spans);
                            cursor = ge;
                        }
                        // 对 COLOR_DEFAULT 且仅高亮前导符号的规则（如 Markdown 列表项 `- ...`），
                        // 只消费捕获组前缀，允许后续的 **加粗**、`代码`、链接继续正常着色。
                        let consume_to = if it.color == 0 && max_cap_end > start_at && max_cap_end < end_at {
                            max_cap_end
                        } else {
                            if cursor < end_at {
                                set_color(it.color, cursor, &mut cur_color, &mut cur_start, &mut spans);
                            }
                            end_at
                        };
                        i = consume_to;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mac::interpret;
    use std::path::PathBuf;

    #[test]
    fn markdown_table_exit_and_list_inline_highlight() {
        let syn_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../assets/reference/syntax");
        let const_src = std::fs::read_to_string(syn_dir.join("const.mac")).unwrap();
        let md_src = std::fs::read_to_string(syn_dir.join("markdown.mac")).unwrap();
        let mut files = std::collections::HashMap::new();
        files.insert("const.mac".to_string(), const_src);
        files.insert("markdown.mac".to_string(), md_src.clone());
        let parsed = interpret(&md_src, &files, "markdown.mac");
        let compiled = compile(&parsed.root);
        let lines = vec![
            "# Title".to_string(),
            "| A | B |".to_string(),
            "| --- | --- |".to_string(),
            "| **bold** | `code` |".to_string(),
            "".to_string(),
            "## After Table".to_string(),
            "- **list bold** and `inline`".to_string(),
            "正文 **含 `AGENTS.md` 粗体** 结束".to_string(),
        ];
        let got = highlight_lines(&lines, &compiled, 100);
        // 表格后的 ## 标题应为 COLOR_WORD1 (16)
        assert!(
            got[5].iter().any(|s| s.color == 16 && s.start == 0),
            "heading after table should get COLOR_WORD1, got {:?}",
            got[5]
        );
        // 列表行内 **list bold** 应为 COLOR_HIGHLIGHT2 (21)，`inline` 应为 COLOR_COMMENT1 (1)
        let line6 = &lines[6];
        let b_pos = line6.find("**list bold**").unwrap();
        let c_pos = line6.find("`inline`").unwrap();
        assert!(
            got[6].iter().any(|s| s.color == 21 && s.start == b_pos),
            "list bold should get COLOR_HIGHLIGHT2, got {:?}",
            got[6]
        );
        assert!(
            got[6].iter().any(|s| s.color == 1 && s.start == c_pos),
            "list inline code should get COLOR_COMMENT1, got {:?}",
            got[6]
        );
        // 粗体内嵌 `AGENTS.md` 应透出为 COLOR_COMMENT1 (1)，前后保持 COLOR_HIGHLIGHT2 (21)
        let line7 = &lines[7];
        let inner_pos = line7.find("`AGENTS.md`").unwrap();
        assert!(
            got[7].iter().any(|s| s.color == 1 && s.start == inner_pos),
            "nested inline code inside bold should get COLOR_COMMENT1, got {:?}",
            got[7]
        );
        assert!(
            got[7].iter().any(|s| s.color == 21 && s.end == inner_pos),
            "bold prefix before nested code should stay COLOR_HIGHLIGHT2, got {:?}",
            got[7]
        );
    }
}
