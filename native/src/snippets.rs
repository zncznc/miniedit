// 代码片段 (.snippet) 与调用提示 (.ecp) 解析引擎

use std::collections::HashMap;
use std::path::Path;

use fancy_regex::Regex;

use crate::bundle::read_text;

#[derive(Clone, Debug)]
pub struct Snippet {
    pub title: String,
    pub trigger: String,
    pub body: String,
}

pub fn parse_snippet(text: &str) -> Vec<Snippet> {
    let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut out = Vec::new();
    let mut cur_title = String::new();
    let mut cur_trig = String::new();
    let mut cur_body = Vec::new();

    let flush = |t: &mut String, g: &mut String, b: &mut Vec<String>, out: &mut Vec<Snippet>| {
        if !t.is_empty() && !b.is_empty() {
            out.push(Snippet {
                title: t.clone(),
                trigger: g.clone(),
                body: b.join("\n"),
            });
        }
        t.clear();
        g.clear();
        b.clear();
    };

    for raw in stripped.lines() {
        let line = raw.trim_end_matches('\r');
        if line.starts_with("#title=") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("#t=") {
            flush(&mut cur_title, &mut cur_trig, &mut cur_body, &mut out);
            cur_title = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix("#g=") {
            cur_trig = rest.trim().to_string();
        } else if !cur_title.is_empty() {
            cur_body.push(line.to_string());
        }
    }
    flush(&mut cur_title, &mut cur_trig, &mut cur_body, &mut out);
    out
}

pub fn expand_snippet_body(body: &str, selection: &str) -> String {
    let s = body.replace("$SELECTION", selection);
    let re = Regex::new(r"\$\{\d+:([^}]*)\}").unwrap();
    let s1 = re.replace_all(&s, "$1").into_owned();
    let re2 = Regex::new(r"\$\d+").unwrap();
    re2.replace_all(&s1, "").into_owned()
}

pub fn parse_ecp(text: &str) -> HashMap<String, String> {
    let stripped = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut map = HashMap::new();
    for raw in stripped.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let sig = line.split("\\n").next().unwrap_or(line).trim();
        if let Some(paren) = sig.find('(') {
            let fname = sig[..paren].trim().to_lowercase();
            if !fname.is_empty() {
                map.entry(fname).or_insert_with(|| sig.to_string());
            }
        }
    }
    map
}

pub fn load_snippets_and_calltips(
    ref_dir: &Path,
) -> (HashMap<String, Vec<Snippet>>, HashMap<String, HashMap<String, String>>) {
    let mut snippets = HashMap::new();
    let snip_dir = ref_dir.join("snippet");
    if let Ok(rd) = std::fs::read_dir(&snip_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("snippet") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let parsed = parse_snippet(&read_text(&p));
                    if !parsed.is_empty() {
                        snippets.insert(stem.to_lowercase(), parsed);
                    }
                }
            }
        }
    }

    let mut calltips = HashMap::new();
    let ct_dir = ref_dir.join("calltip");
    if let Ok(rd) = std::fs::read_dir(&ct_dir) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.extension().and_then(|e| e.to_str()) == Some("ecp") {
                if let Some(stem) = p.file_stem().and_then(|s| s.to_str()) {
                    let parsed = parse_ecp(&read_text(&p));
                    if !parsed.is_empty() {
                        calltips.insert(stem.to_lowercase(), parsed);
                    }
                }
            }
        }
    }
    (snippets, calltips)
}

pub fn snippet_key_for_syntax(syntax_name: &str) -> &'static str {
    match syntax_name.strip_suffix(".mac").unwrap_or(syntax_name) {
        "python" => "py",
        "c" | "cpp" => "c",
        "js" | "typescript" => "js",
        "html" => "html",
        "css" => "css",
        "java" => "java",
        "php" => "php",
        "lua" => "lua",
        "perl" => "perl",
        "bat" => "bat",
        "nsis" => "nsis",
        "vbscript" => "vbs",
        _ => "js",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_expand_snippet_ecp() {
        let sn = parse_snippet("#title=Py\n#t=For\n#g=for\nfor ${1:x} in ${2:items}:\n\t${0:pass}");
        assert_eq!(sn.len(), 1);
        assert_eq!(sn[0].trigger, "for");
        assert_eq!(expand_snippet_body(&sn[0].body, ""), "for x in items:\n\tpass");

        let ecp = parse_ecp("abs(int x):int\\nReturns abs\n");
        assert_eq!(ecp.get("abs").map(String::as_str), Some("abs(int x):int"));
    }
}
