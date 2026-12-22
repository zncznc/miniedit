// 内置行级 Diff 对比引擎 & 十六进制 (HEX) 视图格式化

pub fn format_hex_lines(bytes: &[u8], max_bytes: usize) -> Vec<String> {
    let limit = bytes.len().min(max_bytes);
    let mut out = Vec::with_capacity((limit + 15) / 16 + 1);
    for (row, chunk) in bytes[..limit].chunks(16).enumerate() {
        let addr = row * 16;
        let mut hex_part = String::with_capacity(48);
        let mut asc_part = String::with_capacity(16);
        for i in 0..16 {
            if i == 8 {
                hex_part.push(' ');
            }
            if i < chunk.len() {
                let b = chunk[i];
                hex_part.push_str(&format!("{:02X} ", b));
                asc_part.push(if (0x20..=0x7E).contains(&b) { b as char } else { '.' });
            } else {
                hex_part.push_str("   ");
                asc_part.push(' ');
            }
        }
        out.push(format!("{:08X}:  {} |{}|", addr, hex_part, asc_part));
    }
    if bytes.len() > max_bytes {
        out.push(format!("... (共 {} 字节，已预览前 {} 字节)", bytes.len(), max_bytes));
    }
    out
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DiffOptions {
    pub ignore_case: bool,
    pub ignore_trailing_ws: bool,
    pub ignore_all_ws: bool,
    pub ignore_blank_lines: bool,
    pub inline_diff: bool,
}

fn norm_line(s: &str, opt: &DiffOptions) -> String {
    let mut t = if opt.ignore_all_ws {
        s.chars().filter(|c| !c.is_whitespace()).collect::<String>()
    } else if opt.ignore_trailing_ws {
        s.trim_end().to_string()
    } else {
        s.to_string()
    };
    if opt.ignore_case {
        t = t.to_lowercase();
    }
    t
}

fn inline_snippet(old_line: &str, new_line: &str) -> Option<String> {
    if old_line == new_line {
        return None;
    }
    let a: Vec<char> = old_line.chars().collect();
    let b: Vec<char> = new_line.chars().collect();
    let mut pre = 0usize;
    while pre < a.len() && pre < b.len() && a[pre] == b[pre] {
        pre += 1;
    }
    let mut a_end = a.len();
    let mut b_end = b.len();
    while a_end > pre && b_end > pre && a[a_end - 1] == b[b_end - 1] {
        a_end -= 1;
        b_end -= 1;
    }
    let del: String = a[pre..a_end].iter().collect();
    let ins: String = b[pre..b_end].iter().collect();
    Some(format!("  ~ 行内差异: [-{}/+{}]", del, ins))
}

pub fn diff_lines(a: &[String], b: &[String]) -> Vec<String> {
    diff_lines_with_options(a, b, &DiffOptions::default())
}

pub fn diff_lines_with_options(a: &[String], b: &[String], opt: &DiffOptions) -> Vec<String> {
    const MAX_LINES: usize = 2500;
    let mut out = Vec::new();
    let degraded = a.len() > MAX_LINES || b.len() > MAX_LINES;
    if degraded {
        out.push("# 文件过大，已降级为前 2500 行粗略比较".to_string());
    }
    let a_idx: Vec<(usize, &String)> = a
        .iter()
        .enumerate()
        .filter(|(_, s)| !opt.ignore_blank_lines || !s.trim().is_empty())
        .take(MAX_LINES)
        .collect();
    let b_idx: Vec<(usize, &String)> = b
        .iter()
        .enumerate()
        .filter(|(_, s)| !opt.ignore_blank_lines || !s.trim().is_empty())
        .take(MAX_LINES)
        .collect();
    let a_keys: Vec<String> = a_idx.iter().map(|(_, s)| norm_line(s, opt)).collect();
    let b_keys: Vec<String> = b_idx.iter().map(|(_, s)| norm_line(s, opt)).collect();
    let n = a_keys.len();
    let m = b_keys.len();
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a_keys[i] == b_keys[j] {
                1 + dp[i + 1][j + 1]
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a_keys[i] == b_keys[j] {
            out.push(format!("  {:>4} | {}", a_idx[i].0 + 1, a_idx[i].1));
            i += 1;
            j += 1;
        } else if opt.inline_diff
            && i + 1 <= n
            && j + 1 <= m
            && dp[i + 1][j] == dp[i][j + 1]
            && (i + 1 == n || j + 1 == m || a_keys[i + 1] == b_keys[j + 1])
        {
            out.push(format!("- {:>4} | {}", a_idx[i].0 + 1, a_idx[i].1));
            out.push(format!("+ {:>4} | {}", b_idx[j].0 + 1, b_idx[j].1));
            if let Some(tip) = inline_snippet(a_idx[i].1, b_idx[j].1) {
                out.push(tip);
            }
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(format!("- {:>4} | {}", a_idx[i].0 + 1, a_idx[i].1));
            i += 1;
        } else {
            out.push(format!("+ {:>4} | {}", b_idx[j].0 + 1, b_idx[j].1));
            j += 1;
        }
    }
    while i < n {
        out.push(format!("- {:>4} | {}", a_idx[i].0 + 1, a_idx[i].1));
        i += 1;
    }
    while j < m {
        out.push(format!("+ {:>4} | {}", b_idx[j].0 + 1, b_idx[j].1));
        j += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_and_diff_work() {
        let hex = format_hex_lines(b"MZ\x90\x00Hello", 1024);
        assert_eq!(hex.len(), 1);
        assert!(hex[0].starts_with("00000000:  4D 5A 90 00"));
        assert!(hex[0].contains("|MZ..Hello"));

        let d = diff_lines(&["a".into(), "b".into()], &["a".into(), "c".into()]);
        assert_eq!(d, vec!["  1 | a".replace("  1", "     1"), "-    2 | b".into(), "+    2 | c".into()]);
    }

    #[test]
    fn diff_options_and_inline_work() {
        let a: Vec<String> = vec!["Hello World".into(), "".into(), "foo_123_bar".into()];
        let b: Vec<String> = vec!["hello   world".into(), "foo_456_bar".into()];
        let opt = DiffOptions {
            ignore_case: true,
            ignore_trailing_ws: false,
            ignore_all_ws: true,
            ignore_blank_lines: true,
            inline_diff: true,
        };
        let d = diff_lines_with_options(&a, &b, &opt);
        assert!(d[0].starts_with("     1 | Hello World"));
        assert!(d.iter().any(|l| l.contains("[-123/+456]")));
    }
}
