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
}
