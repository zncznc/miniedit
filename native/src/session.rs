// 会话保存/恢复、新建文档模板与外部浏览器 Markdown/HTML 预览生成

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use crate::state;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SessionEntry {
    pub path: String,
    pub line: usize,
    pub col: usize,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionData {
    pub tabs: Vec<SessionEntry>,
    pub active: usize,
    pub workspace: Option<String>,
}

fn session_file() -> PathBuf {
    state::user_data_dir().join("session.json")
}

pub fn save_session(data: &SessionData) {
    let dir = state::user_data_dir();
    let _ = fs::create_dir_all(&dir);
    if let Ok(json) = serde_json::to_string_pretty(data) {
        let _ = fs::write(session_file(), json);
    }
}

pub fn load_session() -> Option<SessionData> {
    let txt = fs::read_to_string(session_file()).ok()?;
    serde_json::from_str::<SessionData>(&txt).ok()
}

pub fn template_content(kind: &str) -> (&'static str, &'static str, &'static str) {
    match kind {
        "html" => (
            "新建.html",
            "html.mac",
            "<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n  <meta charset=\"UTF-8\">\n  <title>标题</title>\n</head>\n<body>\n  <h1>Hello World</h1>\n</body>\n</html>\n",
        ),
        "cpp" => (
            "新建.cpp",
            "cpp.mac",
            "#include <iostream>\n\nint main() {\n    std::cout << \"Hello, World!\" << std::endl;\n    return 0;\n}\n",
        ),
        "java" => (
            "Main.java",
            "java.mac",
            "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hello, World!\");\n    }\n}\n",
        ),
        "php" => (
            "新建.php",
            "php.mac",
            "<?php\n\necho \"Hello, World!\\n\";\n",
        ),
        "markdown" => (
            "新建.md",
            "markdown.mac",
            "# 文档标题\n\n## 概要\n\n- [ ] 待办事项 1\n- [x] 已完成事项\n\n| 列1 | 列2 |\n| --- | --- |\n| 内容 | 说明 |\n",
        ),
        "json" => (
            "新建.json",
            "json.mac",
            "{\n  \"name\": \"example\",\n  \"version\": \"1.0.0\",\n  \"enabled\": true\n}\n",
        ),
        _ => ("未命名.txt", "txt.mac", ""),
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn render_inline_md(s: &str) -> String {
    let mut out = escape_html(s);
    // 行内代码 `code`
    let mut result = String::with_capacity(out.len());
    let mut rest = out.as_str();
    while let Some(i) = rest.find('`') {
        result.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        if let Some(j) = after.find('`') {
            result.push_str("<code>");
            result.push_str(&after[..j]);
            result.push_str("</code>");
            rest = &after[j + 1..];
        } else {
            result.push('`');
            rest = after;
        }
    }
    result.push_str(rest);
    out = result;
    // 粗体 **bold**
    while let Some(i) = out.find("**") {
        let after = &out[i + 2..];
        if let Some(j) = after.find("**") {
            let inner = after[..j].to_string();
            let rep = format!("<strong>{}</strong>", inner);
            out.replace_range(i..i + 2 + j + 2, &rep);
        } else {
            break;
        }
    }
    out
}

pub fn render_preview_html(title: &str, text: &str, is_markdown: bool, dark: bool) -> String {
    if !is_markdown {
        return text.to_string();
    }
    let (bg, fg, card, border, accent) = if dark {
        ("#1e1f22", "#d4d7dd", "#26282e", "#3c3f48", "#82aaff")
    } else {
        ("#ffffff", "#24292f", "#f6f8fa", "#d0d7de", "#0969da")
    };
    let mut body = String::new();
    let mut in_code = false;
    let mut in_table = false;
    let mut table_header = true;
    for raw in text.lines() {
        let t = raw.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            if in_table {
                body.push_str("</tbody></table>\n");
                in_table = false;
                table_header = true;
            }
            if in_code {
                body.push_str("</code></pre>\n");
                in_code = false;
            } else {
                body.push_str("<pre><code>");
                in_code = true;
            }
            continue;
        }
        if in_code {
            body.push_str(&escape_html(raw));
            body.push('\n');
            continue;
        }
        if t.starts_with('|') && t.ends_with('|') {
            let is_sep = t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t'));
            if is_sep {
                continue;
            }
            if !in_table {
                body.push_str("<table><thead>");
                in_table = true;
                table_header = true;
            }
            let tag = if table_header { "th" } else { "td" };
            body.push_str("<tr>");
            for cell in t.trim_matches('|').split('|') {
                body.push_str(&format!("<{}>{}</{}>", tag, render_inline_md(cell.trim()), tag));
            }
            body.push_str("</tr>\n");
            if table_header {
                body.push_str("</thead><tbody>\n");
                table_header = false;
            }
            continue;
        } else if in_table {
            body.push_str("</tbody></table>\n");
            in_table = false;
            table_header = true;
        }
        if t.is_empty() {
            continue;
        }
        let hashes = t.chars().take_while(|&c| c == '#').count();
        if (1..=6).contains(&hashes) && t[hashes..].starts_with(' ') {
            body.push_str(&format!(
                "<h{}>{}</h{}>\n",
                hashes,
                render_inline_md(t[hashes..].trim()),
                hashes
            ));
        } else if let Some(rest) = t.strip_prefix("- [x] ").or_else(|| t.strip_prefix("- [X] ")) {
            body.push_str(&format!(
                "<p><input type=\"checkbox\" checked disabled> {}</p>\n",
                render_inline_md(rest)
            ));
        } else if let Some(rest) = t.strip_prefix("- [ ] ") {
            body.push_str(&format!(
                "<p><input type=\"checkbox\" disabled> {}</p>\n",
                render_inline_md(rest)
            ));
        } else if let Some(rest) = t.strip_prefix("> ") {
            body.push_str(&format!("<blockquote>{}</blockquote>\n", render_inline_md(rest)));
        } else if let Some(rest) = t.strip_prefix("- ").or_else(|| t.strip_prefix("* ")) {
            body.push_str(&format!("<p>• {}</p>\n", render_inline_md(rest)));
        } else {
            body.push_str(&format!("<p>{}</p>\n", render_inline_md(t)));
        }
    }
    if in_code {
        body.push_str("</code></pre>\n");
    }
    if in_table {
        body.push_str("</tbody></table>\n");
    }
    format!(
        "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"UTF-8\"><title>{}</title>\
         <style>body{{background:{bg};color:{fg};font-family:'Microsoft YaHei UI',sans-serif;max-width:860px;margin:32px auto;padding:0 24px;line-height:1.7;}}\
         h1,h2,h3{{border-bottom:1px solid {border};padding-bottom:6px;}}pre{{background:{card};padding:14px;border-radius:6px;overflow:auto;border:1px solid {border};}}\
         code{{background:{card};padding:2px 5px;border-radius:4px;font-family:Consolas,monospace;}}blockquote{{border-left:4px solid {accent};margin:12px 0;padding:4px 16px;background:{card};}}\
         table{{border-collapse:collapse;margin:14px 0;}}th,td{{border:1px solid {border};padding:6px 12px;}}th{{background:{card};}}</style></head><body>{}</body></html>",
        escape_html(title),
        body
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_and_preview_work() {
        let (t, syn, body) = template_content("html");
        assert!(t.ends_with(".html") && syn == "html.mac" && body.contains("<!DOCTYPE html>"));
        let md = "# 标题\n\n- [x] 完成\n\n| A | B |\n| --- | --- |\n| 1 | `2` |\n";
        let html = render_preview_html("测试", md, true, true);
        assert!(html.contains("<h1>标题</h1>"));
        assert!(html.contains("checked disabled"));
        assert!(html.contains("<code>2</code>"));
        assert!(html.contains("<table>"));
    }
}
