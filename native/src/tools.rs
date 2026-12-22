// 纯文本工具集：Base64 编解码、排序、去重、全半角转换、数字求和、序列号、统计

pub fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((input.len() + 2) / 3 * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

pub fn base64_decode(input: &str) -> Result<Vec<u8>, &'static str> {
    fn val(b: u8) -> Option<u32> {
        match b {
            b'A'..=b'Z' => Some((b - b'A') as u32),
            b'a'..=b'z' => Some((b - b'a' + 26) as u32),
            b'0'..=b'9' => Some((b - b'0' + 52) as u32),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    }
    let clean: Vec<u8> = input.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if clean.len() % 4 != 0 {
        return Err("Base64 长度无效");
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks(4) {
        let a = val(chunk[0]).ok_or("Base64 字符无效")?;
        let b = val(chunk[1]).ok_or("Base64 字符无效")?;
        let c = if chunk[2] == b'=' { None } else { Some(val(chunk[2]).ok_or("Base64 字符无效")?) };
        let d = if chunk[3] == b'=' { None } else { Some(val(chunk[3]).ok_or("Base64 字符无效")?) };
        let n = (a << 18) | (b << 12) | (c.unwrap_or(0) << 6) | d.unwrap_or(0);
        out.push(((n >> 16) & 0xff) as u8);
        if c.is_some() {
            out.push(((n >> 8) & 0xff) as u8);
        }
        if d.is_some() {
            out.push((n & 0xff) as u8);
        }
    }
    Ok(out)
}

pub fn capitalize_words(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut prev_alnum = false;
    for ch in s.chars() {
        let is_alnum = ch.is_alphanumeric();
        if is_alnum && !prev_alnum {
            for u in ch.to_uppercase() {
                out.push(u);
            }
        } else if is_alnum {
            for l in ch.to_lowercase() {
                out.push(l);
            }
        } else {
            out.push(ch);
        }
        prev_alnum = is_alnum;
    }
    out
}

pub fn invert_case(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch.is_lowercase() {
            for u in ch.to_uppercase() {
                out.push(u);
            }
        } else if ch.is_uppercase() {
            for l in ch.to_lowercase() {
                out.push(l);
            }
        } else {
            out.push(ch);
        }
    }
    out
}

pub fn to_halfwidth(s: &str) -> String {
    s.chars()
        .map(|ch| match ch {
            '\u{3000}' => ' ',
            '\u{FF01}'..='\u{FF5E}' => char::from_u32(ch as u32 - 0xFEE0).unwrap_or(ch),
            _ => ch,
        })
        .collect()
}

pub fn to_fullwidth(s: &str) -> String {
    s.chars()
        .map(|ch| match ch {
            ' ' => '\u{3000}',
            '!'..='~' => char::from_u32(ch as u32 + 0xFEE0).unwrap_or(ch),
            _ => ch,
        })
        .collect()
}

pub fn sum_numbers_in_text(s: &str) -> (f64, usize) {
    let mut sum = 0.0f64;
    let mut cnt = 0usize;
    let mut tok = String::new();
    let flush = |t: &mut String, sum: &mut f64, cnt: &mut usize| {
        if !t.is_empty() {
            if let Ok(v) = t.parse::<f64>() {
                *sum += v;
                *cnt += 1;
            }
            t.clear();
        }
    };
    for ch in s.chars() {
        if ch.is_ascii_digit() || ch == '.' || (ch == '-' && tok.is_empty()) {
            tok.push(ch);
        } else {
            flush(&mut tok, &mut sum, &mut cnt);
        }
    }
    flush(&mut tok, &mut sum, &mut cnt);
    (sum, cnt)
}

pub fn local_datetime_str(want_date: bool, want_time: bool) -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    match (want_date, want_time) {
        (true, true) => format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        ),
        (true, false) => format!("{:04}-{:02}-{:02}", st.wYear, st.wMonth, st.wDay),
        (false, true) => format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond),
        _ => String::new(),
    }
}

pub fn encrypt_text(s: &str) -> String {
    let key = b"MiniEdit2026Key!";
    let bytes: Vec<u8> = s
        .as_bytes()
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect();
    format!("ME_ENC:{}", base64_encode(&bytes))
}

pub fn decrypt_text(s: &str) -> Result<String, &'static str> {
    let payload = s.trim().strip_prefix("ME_ENC:").ok_or("缺少 ME_ENC: 前缀")?;
    let raw = base64_decode(payload)?;
    let key = b"MiniEdit2026Key!";
    let dec: Vec<u8> = raw
        .iter()
        .enumerate()
        .map(|(i, b)| b ^ key[i % key.len()])
        .collect();
    String::from_utf8(dec).map_err(|_| "解密内容不是有效 UTF-8")
}

pub struct DocStats {
    pub lines: usize,
    pub chars_with_spaces: usize,
    pub chars_no_spaces: usize,
    pub words: usize,
    pub utf8_bytes: usize,
}

pub fn compute_stats(lines: &[String]) -> DocStats {
    let mut chars_with_spaces = 0usize;
    let mut chars_no_spaces = 0usize;
    let mut words = 0usize;
    let mut utf8_bytes = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        if idx > 0 {
            utf8_bytes += 1;
        }
        utf8_bytes += line.len();
        let mut in_word = false;
        for ch in line.chars() {
            chars_with_spaces += 1;
            if !ch.is_whitespace() {
                chars_no_spaces += 1;
                if !in_word {
                    words += 1;
                    in_word = true;
                }
            } else {
                in_word = false;
            }
        }
    }
    DocStats {
        lines: lines.len(),
        chars_with_spaces,
        chars_no_spaces,
        words,
        utf8_bytes,
    }
}

// ─── JSON / JSONC 工具集 ────────────────────────────────────────────────────

pub fn strip_jsonc_comments(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let mut i = 0usize;
    let mut in_str = false;
    let mut escape = false;
    while i < chars.len() {
        let ch = chars[i];
        if in_str {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if ch == '"' {
            in_str = true;
            out.push(ch);
            i += 1;
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            i += 2;
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < chars.len() && !(chars[i] == '*' && chars[i + 1] == '/') {
                if chars[i] == '\n' {
                    out.push('\n');
                }
                i += 1;
            }
            if i + 1 < chars.len() {
                i += 2;
            } else {
                break;
            }
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out
}

fn parse_jsonc(s: &str) -> Result<serde_json::Value, String> {
    let cleaned = strip_jsonc_comments(s);
    serde_json::from_str::<serde_json::Value>(&cleaned)
        .map_err(|e| format!("JSON 语法错误（第 {} 行，第 {} 列）：{}", e.line(), e.column(), e))
}

fn sort_json_value(v: serde_json::Value) -> serde_json::Value {
    match v {
        serde_json::Value::Object(map) => {
            let mut ordered = std::collections::BTreeMap::new();
            for (k, val) in map {
                ordered.insert(k, sort_json_value(val));
            }
            let mut out = serde_json::Map::new();
            for (k, val) in ordered {
                out.insert(k, val);
            }
            serde_json::Value::Object(out)
        }
        serde_json::Value::Array(arr) => {
            serde_json::Value::Array(arr.into_iter().map(sort_json_value).collect())
        }
        other => other,
    }
}

pub fn json_format(s: &str) -> Result<String, String> {
    let v = parse_jsonc(s)?;
    serde_json::to_string_pretty(&v).map_err(|e| format!("JSON 格式化失败：{}", e))
}

pub fn json_minify(s: &str) -> Result<String, String> {
    let v = parse_jsonc(s)?;
    serde_json::to_string(&v).map_err(|e| format!("JSON 压缩失败：{}", e))
}

pub fn json_sort_and_format(s: &str) -> Result<String, String> {
    let v = sort_json_value(parse_jsonc(s)?);
    serde_json::to_string_pretty(&v).map_err(|e| format!("JSON 排序格式化失败：{}", e))
}

pub fn json_validate(s: &str) -> Result<String, String> {
    let v = parse_jsonc(s)?;
    let desc = match v {
        serde_json::Value::Object(m) => format!("JSON 校验通过：对象，含 {} 个顶层键", m.len()),
        serde_json::Value::Array(a) => format!("JSON 校验通过：数组，含 {} 项", a.len()),
        serde_json::Value::String(_) => "JSON 校验通过：字符串".to_string(),
        serde_json::Value::Number(_) => "JSON 校验通过：数值".to_string(),
        serde_json::Value::Bool(_) => "JSON 校验通过：布尔值".to_string(),
        serde_json::Value::Null => "JSON 校验通过：null".to_string(),
    };
    Ok(desc)
}

pub fn json_escape(s: &str) -> String {
    let encoded = serde_json::to_string(s).unwrap_or_default();
    if encoded.len() >= 2 && encoded.starts_with('"') && encoded.ends_with('"') {
        encoded[1..encoded.len() - 1].to_string()
    } else {
        encoded
    }
}

pub fn json_unescape(s: &str) -> Result<String, String> {
    let trimmed = s.trim();
    let candidate = if trimmed.len() >= 2 && trimmed.starts_with('"') && trimmed.ends_with('"') {
        trimmed.to_string()
    } else {
        format!("\"{}\"", s)
    };
    serde_json::from_str::<String>(&candidate).map_err(|e| format!("JSON 反转义失败：{}", e))
}

// ─── Markdown GFM 工具集 ────────────────────────────────────────────────────

pub fn display_width(s: &str) -> usize {
    s.chars()
        .map(|ch| {
            let cp = ch as u32;
            if (0x1100..=0x115F).contains(&cp)
                || (0x2E80..=0xA4CF).contains(&cp)
                || (0xAC00..=0xD7A3).contains(&cp)
                || (0xF900..=0xFAFF).contains(&cp)
                || (0xFE10..=0xFE19).contains(&cp)
                || (0xFE30..=0xFE6F).contains(&cp)
                || (0xFF00..=0xFF60).contains(&cp)
                || (0xFFE0..=0xFFE6).contains(&cp)
                || (0x20000..=0x2FFFD).contains(&cp)
                || (0x30000..=0x3FFFD).contains(&cp)
            {
                2
            } else {
                1
            }
        })
        .sum()
}

pub fn split_md_cells(line: &str) -> Vec<String> {
    let mut t = line.trim();
    if let Some(rest) = t.strip_prefix('|') {
        t = rest;
    }
    if t.ends_with('|') && !t.ends_with("\\|") {
        t = &t[..t.len() - 1];
    }
    let chars: Vec<char> = t.chars().collect();
    let mut cells = Vec::new();
    let mut cur = String::new();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' && i + 1 < chars.len() && chars[i + 1] == '|' {
            cur.push('\\');
            cur.push('|');
            i += 2;
        } else if chars[i] == '|' {
            cells.push(cur.trim().to_string());
            cur.clear();
            i += 1;
        } else {
            cur.push(chars[i]);
            i += 1;
        }
    }
    cells.push(cur.trim().to_string());
    cells
}

pub fn is_md_delim_row(line: &str) -> bool {
    let t = line.trim();
    if !t.contains('|') || !t.contains('-') {
        return false;
    }
    t.chars()
        .all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'))
}

fn format_md_delim_cell(raw: &str, width: usize) -> String {
    let w = width.max(3);
    let t = raw.trim();
    let left = t.starts_with(':');
    let right = t.ends_with(':');
    match (left, right) {
        (true, true) => format!(":{}:", "-".repeat(w.saturating_sub(2).max(1))),
        (true, false) => format!(":{}", "-".repeat(w.saturating_sub(1).max(2))),
        (false, true) => format!("{}:", "-".repeat(w.saturating_sub(1).max(2))),
        (false, false) => "-".repeat(w),
    }
}

pub fn markdown_format_tables(lines: &[String]) -> (Vec<String>, usize) {
    let mut out = lines.to_vec();
    let mut i = 0usize;
    let mut table_count = 0usize;
    while i + 1 < out.len() {
        if out[i].contains('|') && is_md_delim_row(&out[i + 1]) {
            let start = i;
            let mut end = i + 2;
            while end < out.len() && out[end].trim().contains('|') {
                end += 1;
            }
            let mut rows: Vec<Vec<String>> = out[start..end]
                .iter()
                .map(|l| split_md_cells(l))
                .collect();
            let cols = rows.iter().map(|r| r.len()).max().unwrap_or(0);
            if cols > 0 {
                for r in &mut rows {
                    r.resize(cols, String::new());
                }
                let mut widths = vec![3usize; cols];
                for (r_idx, r) in rows.iter().enumerate() {
                    if r_idx == 1 {
                        continue;
                    }
                    for (c_idx, cell) in r.iter().enumerate() {
                        widths[c_idx] = widths[c_idx].max(display_width(cell));
                    }
                }
                for (r_idx, r) in rows.iter().enumerate() {
                    let mut line_out = String::new();
                    for (c_idx, cell) in r.iter().enumerate() {
                        line_out.push_str("| ");
                        if r_idx == 1 {
                            line_out.push_str(&format_md_delim_cell(cell, widths[c_idx]));
                        } else {
                            let pad = widths[c_idx].saturating_sub(display_width(cell));
                            line_out.push_str(cell);
                            for _ in 0..pad {
                                line_out.push(' ');
                            }
                        }
                        line_out.push(' ');
                    }
                    line_out.push('|');
                    out[start + r_idx] = line_out;
                }
                table_count += 1;
            }
            i = end;
        } else {
            i += 1;
        }
    }
    (out, table_count)
}

pub fn markdown_insert_table(rows: usize, cols: usize) -> String {
    let r = rows.clamp(1, 50);
    let c = cols.clamp(1, 20);
    let mut lines = Vec::with_capacity(r + 2);
    let mut head = String::new();
    let mut sep = String::new();
    for i in 0..c {
        head.push_str(&format!("| 列{} ", i + 1));
        sep.push_str("| --- ");
    }
    head.push('|');
    sep.push('|');
    lines.push(head);
    lines.push(sep);
    for _ in 0..r {
        let mut row = String::new();
        for _ in 0..c {
            row.push_str("|     ");
        }
        row.push('|');
        lines.push(row);
    }
    lines.join("\n")
}

pub fn markdown_toggle_task_lines(lines: &[String], start: usize, end: usize) -> Vec<String> {
    let mut out = lines.to_vec();
    let hi = end.min(out.len().saturating_sub(1));
    for line in out.iter_mut().take(hi + 1).skip(start) {
        let indent_len = line.len() - line.trim_start().len();
        let (indent, rest) = line.split_at(indent_len);
        let new_rest = if let Some(after) = rest.strip_prefix("- [ ] ") {
            format!("- [x] {}", after)
        } else if let Some(after) = rest
            .strip_prefix("- [x] ")
            .or_else(|| rest.strip_prefix("- [X] "))
        {
            format!("- [ ] {}", after)
        } else if rest == "- [ ]" {
            "- [x]".to_string()
        } else if rest == "- [x]" || rest == "- [X]" {
            "- [ ]".to_string()
        } else {
            format!("- [ ] {}", rest)
        };
        *line = format!("{}{}", indent, new_rest);
    }
    out
}

pub fn markdown_set_heading(line: &str, level: usize) -> String {
    let lv = level.clamp(1, 6);
    let indent_len = line.len() - line.trim_start().len();
    let (indent, rest) = line.split_at(indent_len);
    let hash_count = rest.chars().take_while(|&c| c == '#').count();
    let (cur_level, body) = if (1..=6).contains(&hash_count) {
        let after = &rest[hash_count..];
        if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
            (hash_count, after.trim_start())
        } else {
            (0, rest)
        }
    } else {
        (0, rest)
    };
    if cur_level == lv {
        format!("{}{}", indent, body)
    } else {
        format!("{}{} {}", indent, "#".repeat(lv), body)
    }
}

pub fn markdown_toggle_prefix_lines(text: &str, prefix: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let all_prefixed = lines
        .iter()
        .filter(|l| !l.trim().is_empty())
        .all(|l| l.trim_start().starts_with(prefix));
    lines
        .iter()
        .map(|l| {
            let trimmed_start = l.trim_start();
            let indent = &l[..l.len() - trimmed_start.len()];
            if all_prefixed {
                if let Some(rest) = trimmed_start.strip_prefix(prefix) {
                    format!("{}{}", indent, rest)
                } else {
                    (*l).to_string()
                }
            } else if l.trim().is_empty() {
                (*l).to_string()
            } else {
                format!("{}{}{}", indent, prefix, trimmed_start)
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn markdown_toggle_ordered_lines(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let is_ord = |s: &str| -> Option<usize> {
        let t = s.trim_start();
        let digits = t.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && t[digits..].starts_with(". ") {
            Some((s.len() - t.len()) + digits + 2)
        } else {
            None
        }
    };
    let all_ord = lines.iter().filter(|l| !l.trim().is_empty()).all(|l| is_ord(l).is_some());
    let mut n = 1usize;
    lines
        .iter()
        .map(|l| {
            if l.trim().is_empty() {
                return (*l).to_string();
            }
            if all_ord {
                if let Some(cut) = is_ord(l) {
                    let indent = &l[..l.len() - l.trim_start().len()];
                    return format!("{}{}", indent, &l[cut..]);
                }
                (*l).to_string()
            } else {
                let indent = &l[..l.len() - l.trim_start().len()];
                let out = format!("{}{}. {}", indent, n, l.trim_start());
                n += 1;
                out
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn markdown_toggle_task_done_lines(lines: &[String], start_line: usize, end_line: usize) -> Vec<String> {
    let s = start_line.min(lines.len().saturating_sub(1));
    let e = end_line.min(lines.len().saturating_sub(1));
    let mut out = lines.to_vec();
    for line in out.iter_mut().take(e + 1).skip(s) {
        let trimmed = line.trim_start();
        let indent = line[..line.len() - trimmed.len()].to_string();
        if let Some(rest) = trimmed.strip_prefix("- [x] ").or_else(|| trimmed.strip_prefix("- [X] ")) {
            *line = format!("{}- [ ] {}", indent, rest);
        } else if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
            *line = format!("{}- [x] {}", indent, rest);
        } else if let Some(rest) = trimmed.strip_prefix("- ") {
            *line = format!("{}- [x] {}", indent, rest);
        } else {
            *line = format!("{}- [x] {}", indent, trimmed);
        }
    }
    out
}

pub fn markdown_generate_toc(lines: &[String]) -> String {
    let mut toc = Vec::new();
    let mut in_fence = false;
    for l in lines {
        let t = l.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if t.starts_with('#') {
            let lv = t.chars().take_while(|&c| c == '#').count();
            if (1..=6).contains(&lv) {
                let rest = t[lv..].trim();
                if !rest.is_empty() && (t.len() == lv || t[lv..].starts_with(' ') || t[lv..].starts_with('\t')) {
                    let indent = "  ".repeat(lv - 1);
                    let slug: String = rest
                        .to_lowercase()
                        .chars()
                        .map(|c| if c.is_alphanumeric() || c == '-' || c > '\u{7f}' { c } else { '-' })
                        .collect();
                    toc.push(format!("{}- [{}](#{})", indent, rest, slug.trim_matches('-')));
                }
            }
        }
    }
    if toc.is_empty() {
        "- (无标题)".to_string()
    } else {
        toc.join("\n")
    }
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn md_inline_to_html(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '`' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '`') {
                let code: String = chars[i + 1..i + 1 + end].iter().collect();
                out.push_str("<code>");
                out.push_str(&html_escape(&code));
                out.push_str("</code>");
                i += end + 2;
                continue;
            }
        }
        if i + 1 < chars.len() && chars[i] == '*' && chars[i + 1] == '*' {
            if let Some(pos) = (i + 2..chars.len().saturating_sub(1)).find(|&k| chars[k] == '*' && chars[k + 1] == '*') {
                let inner: String = chars[i + 2..pos].iter().collect();
                out.push_str("<strong>");
                out.push_str(&md_inline_to_html(&inner));
                out.push_str("</strong>");
                i = pos + 2;
                continue;
            }
        }
        if i + 1 < chars.len() && chars[i] == '~' && chars[i + 1] == '~' {
            if let Some(pos) = (i + 2..chars.len().saturating_sub(1)).find(|&k| chars[k] == '~' && chars[k + 1] == '~') {
                let inner: String = chars[i + 2..pos].iter().collect();
                out.push_str("<del>");
                out.push_str(&md_inline_to_html(&inner));
                out.push_str("</del>");
                i = pos + 2;
                continue;
            }
        }
        if chars[i] == '*' {
            if let Some(end) = chars[i + 1..].iter().position(|&c| c == '*') {
                if end > 0 {
                    let inner: String = chars[i + 1..i + 1 + end].iter().collect();
                    out.push_str("<em>");
                    out.push_str(&html_escape(&inner));
                    out.push_str("</em>");
                    i += end + 2;
                    continue;
                }
            }
        }
        if chars[i] == '!' && i + 1 < chars.len() && chars[i + 1] == '[' {
            let s: String = chars[i + 2..].iter().collect();
            if let Some(rb) = s.find("](") {
                if let Some(rp) = s[rb + 2..].find(')') {
                    let alt = &s[..rb];
                    let url = &s[rb + 2..rb + 2 + rp];
                    out.push_str(&format!("<img src=\"{}\" alt=\"{}\" style=\"max-width:100%\">", html_escape(url), html_escape(alt)));
                    i += 2 + s[..rb + 2 + rp + 1].chars().count();
                    continue;
                }
            }
        }
        if chars[i] == '[' {
            let s: String = chars[i + 1..].iter().collect();
            if let Some(rb) = s.find("](") {
                if let Some(rp) = s[rb + 2..].find(')') {
                    let label = &s[..rb];
                    let url = &s[rb + 2..rb + 2 + rp];
                    out.push_str(&format!("<a href=\"{}\">{}</a>", html_escape(url), html_escape(label)));
                    i += 1 + s[..rb + 2 + rp + 1].chars().count();
                    continue;
                }
            }
        }
        match chars[i] {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            c => out.push(c),
        }
        i += 1;
    }
    out
}

pub fn markdown_to_html(title: &str, lines: &[String], dark: bool, auto_print: bool) -> String {
    let mut body = String::new();
    let mut i = 0;
    let mut in_code = false;
    while i < lines.len() {
        let line = &lines[i];
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if !in_code {
                in_code = true;
                body.push_str("<pre><code>");
            } else {
                in_code = false;
                body.push_str("</code></pre>\n");
            }
            i += 1;
            continue;
        }
        if in_code {
            body.push_str(&html_escape(line));
            body.push('\n');
            i += 1;
            continue;
        }
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed == "---" || trimmed == "***" || trimmed == "* * *" || trimmed == "- - -" {
            body.push_str("<hr>\n");
            i += 1;
            continue;
        }
        if trimmed.starts_with('#') {
            let lv = trimmed.chars().take_while(|&c| c == '#').count();
            if (1..=6).contains(&lv) && (trimmed.len() == lv || trimmed[lv..].starts_with(' ') || trimmed[lv..].starts_with('\t')) {
                let text = trimmed[lv..].trim();
                body.push_str(&format!("<h{}>{}</h{}>\n", lv, md_inline_to_html(text), lv));
                i += 1;
                continue;
            }
        }
        if trimmed.starts_with('|') && i + 1 < lines.len() && is_md_delim_row(&lines[i + 1]) {
            body.push_str("<table><thead><tr>");
            for c in split_md_cells(line) {
                body.push_str(&format!("<th>{}</th>", md_inline_to_html(c.trim())));
            }
            body.push_str("</tr></thead><tbody>\n");
            i += 2;
            while i < lines.len() && lines[i].trim_start().starts_with('|') {
                body.push_str("<tr>");
                for c in split_md_cells(&lines[i]) {
                    body.push_str(&format!("<td>{}</td>", md_inline_to_html(c.trim())));
                }
                body.push_str("</tr>\n");
                i += 1;
            }
            body.push_str("</tbody></table>\n");
            continue;
        }
        if trimmed.starts_with('>') {
            let text = trimmed.trim_start_matches('>').trim_start();
            body.push_str(&format!("<blockquote>{}</blockquote>\n", md_inline_to_html(text)));
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- [x] ").or_else(|| trimmed.strip_prefix("- [X] ")) {
            body.push_str(&format!("<p class=\"task\"><input type=\"checkbox\" checked disabled> {}</p>\n", md_inline_to_html(rest)));
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- [ ] ") {
            body.push_str(&format!("<p class=\"task\"><input type=\"checkbox\" disabled> {}</p>\n", md_inline_to_html(rest)));
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("- ").or_else(|| trimmed.strip_prefix("* ")).or_else(|| trimmed.strip_prefix("+ ")) {
            body.push_str("<ul>\n");
            let mut cur = rest;
            loop {
                body.push_str(&format!("<li>{}</li>\n", md_inline_to_html(cur)));
                i += 1;
                if i >= lines.len() {
                    break;
                }
                let nt = lines[i].trim_start();
                if let Some(r) = nt.strip_prefix("- ").or_else(|| nt.strip_prefix("* ")).or_else(|| nt.strip_prefix("+ ")) {
                    cur = r;
                } else {
                    break;
                }
            }
            body.push_str("</ul>\n");
            continue;
        }
        body.push_str(&format!("<p>{}</p>\n", md_inline_to_html(line)));
        i += 1;
    }
    if in_code {
        body.push_str("</code></pre>\n");
    }
    let (bg, fg, border, code_bg, link_fg) = if dark {
        ("#1e1e1e", "#d4d4d4", "#3c3c3c", "#2d2d30", "#58a6ff")
    } else {
        ("#ffffff", "#24292f", "#d0d7de", "#f6f8fa", "#0969da")
    };
    let print_js = if auto_print {
        "<script>window.addEventListener('load',function(){setTimeout(function(){window.print();},120);});</script>"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{}</title>\
<style>body{{font-family:'Microsoft YaHei UI',system-ui,sans-serif;line-height:1.68;max-width:880px;margin:28px auto;padding:0 24px;background:{};color:{};}}\
h1,h2{{border-bottom:1px solid {};padding-bottom:.3em;}}h1,h2,h3,h4,h5,h6{{margin-top:1.3em;margin-bottom:.5em;}}\
code{{background:{};padding:.15em .4em;border-radius:4px;font-family:Consolas,'Courier New',monospace;font-size:.92em;}}\
pre{{background:{};padding:12px 16px;border-radius:6px;overflow:auto;border:1px solid {};}}pre code{{padding:0;background:none;}}\
blockquote{{border-left:4px solid #3b82f6;margin:10px 0;padding:4px 14px;opacity:.88;}}\
table{{border-collapse:collapse;width:100%;margin:12px 0;}}th,td{{border:1px solid {};padding:6px 12px;text-align:left;}}th{{background:{};}}\
a{{color:{};}}hr{{border:none;border-top:1px solid {};margin:18px 0;}}p.task{{margin:4px 0;}}\
@media print{{body{{background:#fff;color:#000;max-width:none;margin:0;padding:12mm;}}@page{{margin:14mm;}}}}</style>{}</head><body>\n{}\n</body></html>",
        html_escape(title), bg, fg, border, code_bg, code_bg, border, border, code_bg, link_fg, border, print_js, body
    )
}

pub fn plain_code_to_print_html(title: &str, lines: &[String]) -> String {
    let mut pre = String::new();
    for (idx, l) in lines.iter().enumerate() {
        pre.push_str(&format!("<span class=\"ln\">{:>4}</span> {}\n", idx + 1, html_escape(l)));
    }
    format!(
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>{}</title>\
<style>body{{font-family:Consolas,'Microsoft YaHei UI',monospace;font-size:12px;line-height:1.5;color:#111;margin:0;padding:10mm;}}\
h3{{margin:0 0 10px 0;font-size:14px;border-bottom:1px solid #ccc;padding-bottom:4px;}}\
pre{{margin:0;white-space:pre-wrap;word-break:break-all;}}.ln{{color:#888;user-select:none;padding-right:8px;}}\
@page{{margin:12mm;}}</style>\
<script>window.addEventListener('load',function(){{setTimeout(function(){{window.print();}},120);}});</script>\
</head><body><h3>{}</h3><pre>{}</pre></body></html>",
        html_escape(title),
        html_escape(title),
        pre
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortMethod {
    Alpha,
    Numeric,
    Length,
}

#[derive(Clone, Debug)]
pub struct SortOptions {
    pub desc: bool,
    pub case_sensitive: bool,
    pub dedup: bool,
    pub remove_blank: bool,
    pub method: SortMethod,
    pub to_new_doc: bool,
    pub selection_only: bool,
}

impl Default for SortOptions {
    fn default() -> Self {
        Self {
            desc: false,
            case_sensitive: false,
            dedup: false,
            remove_blank: false,
            method: SortMethod::Alpha,
            to_new_doc: false,
            selection_only: false,
        }
    }
}

fn extract_leading_number(s: &str) -> Option<f64> {
    let t = s.trim_start();
    let end = t
        .char_indices()
        .take_while(|(i, c)| c.is_ascii_digit() || (*c == '-' && *i == 0) || *c == '.')
        .last()
        .map(|(i, c)| i + c.len_utf8())?;
    t[..end].parse::<f64>().ok()
}

pub fn advanced_sort_lines(lines: &[String], opts: &SortOptions) -> Vec<String> {
    let mut items: Vec<String> = if opts.remove_blank {
        lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect()
    } else {
        lines.to_vec()
    };
    items.sort_by(|a, b| {
        let ord = match opts.method {
            SortMethod::Alpha => {
                if opts.case_sensitive {
                    a.cmp(b)
                } else {
                    a.to_lowercase().cmp(&b.to_lowercase())
                }
            }
            SortMethod::Numeric => {
                match (extract_leading_number(a), extract_leading_number(b)) {
                    (Some(na), Some(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => a.to_lowercase().cmp(&b.to_lowercase()),
                }
            }
            SortMethod::Length => a.chars().count().cmp(&b.chars().count()).then_with(|| a.cmp(b)),
        };
        if opts.desc { ord.reverse() } else { ord }
    });
    if opts.dedup {
        let mut seen = std::collections::HashSet::new();
        items.retain(|l| {
            let key = if opts.case_sensitive { l.clone() } else { l.to_lowercase() };
            seen.insert(key)
        });
    }
    items
}

#[derive(Clone, Debug)]
pub struct SeqOptions {
    pub start: i64,
    pub step: i64,
    pub count: usize,
    pub pad_width: usize,
    pub hex: bool,
    pub column_insert: bool,
    pub prefix: String,
    pub suffix: String,
}

impl Default for SeqOptions {
    fn default() -> Self {
        Self {
            start: 1,
            step: 1,
            count: 10,
            pad_width: 0,
            hex: false,
            column_insert: false,
            prefix: String::new(),
            suffix: String::new(),
        }
    }
}

pub fn generate_sequence(opts: &SeqOptions) -> Vec<String> {
    let n = opts.count.clamp(1, 10000);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let v = opts.start + opts.step * i as i64;
        let num_str = if opts.hex {
            if opts.pad_width > 0 {
                format!("{:0width$X}", v, width = opts.pad_width)
            } else {
                format!("{:X}", v)
            }
        } else if opts.pad_width > 0 {
            format!("{:0width$}", v, width = opts.pad_width)
        } else {
            v.to_string()
        };
        out.push(format!("{}{}{}", opts.prefix, num_str, opts.suffix));
    }
    out
}

#[derive(Clone, Debug)]
pub struct BatchConvertOptions {
    pub dir: std::path::PathBuf,
    pub filter: String,
    pub include_subdirs: bool,
    pub encoding: String,
    pub eol: String,
}

pub fn batch_convert_files(opts: &BatchConvertOptions) -> Result<(usize, usize), String> {
    if !opts.dir.is_dir() {
        return Err("请选择有效的文件夹路径".to_string());
    }
    let fopts = crate::search::FilesSearchOptions {
        dir: opts.dir.clone(),
        file_filter: opts.filter.clone(),
        include_subdirs: opts.include_subdirs,
        ..Default::default()
    };
    let mut stack = vec![fopts.dir.clone()];
    let mut scanned = 0usize;
    let mut converted = 0usize;
    let filters: Vec<String> = opts
        .filter
        .split(|c| c == ';' || c == ',' || c == ' ')
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().to_lowercase())
        .collect();
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                if opts.include_subdirs {
                    let n = ent.file_name().to_string_lossy().to_lowercase();
                    if !matches!(n.as_str(), ".git" | "target" | "node_modules" | "dist") {
                        stack.push(p);
                    }
                }
                continue;
            }
            if !p.is_file() {
                continue;
            }
            let name = ent.file_name().to_string_lossy().to_lowercase();
            let ok = filters.is_empty()
                || filters.iter().any(|f| {
                    if f == "*" || f == "*.*" {
                        true
                    } else if let Some(ext) = f.strip_prefix("*.") {
                        name.ends_with(&format!(".{}", ext))
                    } else {
                        name.contains(f)
                    }
                });
            if !ok {
                continue;
            }
            scanned += 1;
            let Ok(bytes) = std::fs::read(&p) else {
                continue;
            };
            let det = crate::text::detect(&bytes);
            if det.binary {
                continue;
            }
            let mut body = crate::text::decode_as(&bytes, det.encoding);
            let normalized = body.replace("\r\n", "\n").replace('\r', "\n");
            body = match opts.eol.as_str() {
                "CRLF" => normalized.replace('\n', "\r\n"),
                "LF" => normalized,
                _ => body,
            };
            let out_bytes = crate::text::encode(&body, &opts.encoding);
            if out_bytes != bytes && std::fs::write(&p, out_bytes).is_ok() {
                converted += 1;
            }
        }
    }
    Ok((scanned, converted))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_roundtrip() {
        let raw = "MiniEdit 原生版 123!".as_bytes();
        let enc = base64_encode(raw);
        let dec = base64_decode(&enc).unwrap();
        assert_eq!(dec, raw);
    }

    #[test]
    fn text_transforms() {
        assert_eq!(capitalize_words("hello world_foo"), "Hello World_Foo");
        assert_eq!(invert_case("AbC"), "aBc");
        assert_eq!(to_halfwidth("ＡＢＣ１２３　"), "ABC123 ");
        assert_eq!(to_fullwidth("ABC "), "ＡＢＣ\u{3000}");
        let (sum, cnt) = sum_numbers_in_text("a=10, b=-2.5, c=4.5");
        assert_eq!(cnt, 3);
        assert!((sum - 12.0).abs() < 1e-6);
    }

    #[test]
    fn json_tools_work() {
        let jsonc = "{\n  // comment\n  \"b\": 1,\n  /* block\n  comment */\n  \"a\": \"http://x\"\n}";
        let fmt = json_format(jsonc).unwrap();
        assert!(fmt.contains("\"http://x\""));
        assert!(!fmt.contains("// comment"));
        let min = json_minify(jsonc).unwrap();
        assert_eq!(min, "{\"a\":\"http://x\",\"b\":1}");
        let sorted = json_sort_and_format(jsonc).unwrap();
        assert!(sorted.find("\"a\"").unwrap() < sorted.find("\"b\"").unwrap());
        assert!(json_validate(jsonc).unwrap().contains("2 个顶层键"));
        let err = json_validate("{\n  \"a\": \n}").unwrap_err();
        assert!(err.contains("第 3 行"));
        let esc = json_escape("hi\n\"world\"");
        assert_eq!(esc, "hi\\n\\\"world\\\"");
        assert_eq!(json_unescape(&esc).unwrap(), "hi\n\"world\"");
    }

    #[test]
    fn markdown_tools_work() {
        assert_eq!(display_width("中文ab"), 6);
        let tbl = vec![
            "|名称|值|".to_string(),
            "|---|:---:|".to_string(),
            "|中文|123|".to_string(),
            "|a|4|".to_string(),
        ];
        let (fmt, cnt) = markdown_format_tables(&tbl);
        assert_eq!(cnt, 1);
        assert_eq!(fmt[0], "| 名称 | 值  |");
        assert_eq!(fmt[1], "| ---- | :-: |");
        assert_eq!(fmt[2], "| 中文 | 123 |");
        assert_eq!(fmt[3], "| a    | 4   |");

        let skel = markdown_insert_table(2, 3);
        assert_eq!(skel.lines().count(), 4);

        let tasks = vec!["  todo".to_string(), "- [ ] done".to_string(), "- [x] redo".to_string()];
        let toggled = markdown_toggle_task_lines(&tasks, 0, 2);
        assert_eq!(toggled, vec!["  - [ ] todo", "- [x] done", "- [ ] redo"]);

        assert_eq!(markdown_set_heading("hello", 2), "## hello");
        assert_eq!(markdown_set_heading("## hello", 2), "hello");
        assert_eq!(markdown_set_heading("## hello", 1), "# hello");

        assert_eq!(markdown_toggle_prefix_lines("a\nb", "- "), "- a\n- b");
        assert_eq!(markdown_toggle_prefix_lines("- a\n- b", "- "), "a\nb");
        assert_eq!(markdown_toggle_ordered_lines("a\nb"), "1. a\n2. b");
        let done = markdown_toggle_task_done_lines(&["todo".to_string()], 0, 0);
        assert_eq!(done, vec!["- [x] todo"]);
        let toc = markdown_generate_toc(&["# One".to_string(), "## Two".to_string()]);
        assert!(toc.contains("- [One](#one)") && toc.contains("  - [Two](#two)"));
        let html = markdown_to_html("Doc", &["# Hi".to_string(), "**bold** `x`".to_string()], false, false);
        assert!(html.contains("<h1>Hi</h1>") && html.contains("<strong>bold</strong>") && html.contains("<code>x</code>"));

        // 高级排序 / 序列生成
        let nums = vec!["10 a".into(), "2 b".into(), "".into(), "2 b".into(), "1 c".into()];
        let sorted = advanced_sort_lines(&nums, &SortOptions { method: SortMethod::Numeric, dedup: true, remove_blank: true, ..Default::default() });
        assert_eq!(sorted, vec!["1 c", "2 b", "10 a"]);
        let by_len = advanced_sort_lines(&["aaa".into(), "b".into(), "cc".into()], &SortOptions { method: SortMethod::Length, desc: true, ..Default::default() });
        assert_eq!(by_len, vec!["aaa", "cc", "b"]);
        let seq = generate_sequence(&SeqOptions { start: 10, step: 2, count: 3, pad_width: 3, hex: true, prefix: "0x".into(), ..Default::default() });
        assert_eq!(seq, vec!["0x00A", "0x00C", "0x00E"]);
    }
}
