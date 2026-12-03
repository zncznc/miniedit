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

pub fn diff_lines(a: &[String], b: &[String]) -> Vec<String> {
    let n = a.len().min(2000);
    let m = b.len().min(2000);
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i][j] = if a[i] == b[j] {
                1 + dp[i + 1][j + 1]
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if a[i] == b[j] {
            out.push(format!("  {:>4} | {}", i + 1, a[i]));
            i += 1;
            j += 1;
        } else if dp[i + 1][j] >= dp[i][j + 1] {
            out.push(format!("- {:>4} | {}", i + 1, a[i]));
            i += 1;
        } else {
            out.push(format!("+ {:>4} | {}", j + 1, b[j]));
            j += 1;
        }
    }
    while i < n {
        out.push(format!("- {:>4} | {}", i + 1, a[i]));
        i += 1;
    }
    while j < m {
        out.push(format!("+ {:>4} | {}", j + 1, b[j]));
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
}
