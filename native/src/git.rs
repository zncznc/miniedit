// Git 侧栏面板后端（调用本机 git CLI，CREATE_NO_WINDOW 防黑框）+ 合并冲突解决器

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitFileStatus {
    pub path: String,
    pub status: String,
    pub staged: bool,
    pub conflict: bool,
    pub untracked: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GitRepoState {
    pub root: Option<PathBuf>,
    pub branch: String,
    pub files: Vec<GitFileStatus>,
    pub recent_commits: Vec<String>,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConflictBlock {
    pub start: usize,
    pub sep: usize,
    pub end: usize,
    pub current_label: String,
    pub incoming_label: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConflictChoice {
    Current,
    Incoming,
    Both,
    Neither,
}

fn run_git(dir: &Path, args: &[&str]) -> Result<String, String> {
    let output = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "找不到 git.exe，请确认 Git 已安装并加入 PATH".to_string()
            } else {
                format!("无法执行 git：{}", e)
            }
        })?;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    if output.status.success() {
        Ok(stdout)
    } else {
        let msg = stderr.trim();
        if msg.is_empty() {
            Err(stdout.trim().to_string())
        } else {
            Err(msg.to_string())
        }
    }
}

pub fn find_repo_root(dir: &Path) -> Option<PathBuf> {
    let out = run_git(dir, &["rev-parse", "--show-toplevel"]).ok()?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

pub fn parse_porcelain_status(output: &str) -> (String, Vec<GitFileStatus>) {
    let mut branch = String::new();
    let mut files = Vec::new();
    for raw in output.lines() {
        if let Some(rest) = raw.strip_prefix("## ") {
            let b = rest.split("...").next().unwrap_or(rest).trim();
            branch = if b.starts_with("HEAD (no branch)") {
                "HEAD (分离)".to_string()
            } else if let Some(init) = b.strip_prefix("No commits yet on ") {
                format!("{} (新仓库)", init.trim())
            } else {
                b.to_string()
            };
            continue;
        }
        if raw.len() < 4 {
            continue;
        }
        let bytes = raw.as_bytes();
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let raw_path = raw[3..].trim();
        let path = if let Some((_, new_p)) = raw_path.split_once(" -> ") {
            new_p.trim_matches('"').to_string()
        } else {
            raw_path.trim_matches('"').to_string()
        };
        let xy: String = [x, y].iter().collect();
        let is_conflict = matches!(
            xy.as_str(),
            "UU" | "AA" | "DD" | "AU" | "UA" | "DU" | "UD"
        );
        if is_conflict {
            files.push(GitFileStatus {
                path,
                status: xy,
                staged: false,
                conflict: true,
                untracked: false,
            });
            continue;
        }
        if xy == "??" {
            files.push(GitFileStatus {
                path,
                status: "U".to_string(),
                staged: false,
                conflict: false,
                untracked: true,
            });
            continue;
        }
        if x != ' ' && x != '?' {
            files.push(GitFileStatus {
                path: path.clone(),
                status: x.to_string(),
                staged: true,
                conflict: false,
                untracked: false,
            });
        }
        if y != ' ' && y != '?' {
            files.push(GitFileStatus {
                path,
                status: y.to_string(),
                staged: false,
                conflict: false,
                untracked: false,
            });
        }
    }
    (branch, files)
}

pub fn load_status(dir: &Path) -> GitRepoState {
    let check_dir = if dir.exists() { dir } else { Path::new(".") };
    let root = match find_repo_root(check_dir) {
        Some(r) => r,
        None => {
            let err = match run_git(check_dir, &["--version"]) {
                Ok(_) => "当前目录不是 Git 仓库".to_string(),
                Err(e) => e,
            };
            return GitRepoState {
                root: None,
                branch: String::new(),
                files: Vec::new(),
                recent_commits: Vec::new(),
                error: Some(err),
            };
        }
    };
    let status_out = match run_git(&root, &["status", "--porcelain=v1", "-b"]) {
        Ok(s) => s,
        Err(e) => {
            return GitRepoState {
                root: Some(root),
                branch: String::new(),
                files: Vec::new(),
                recent_commits: Vec::new(),
                error: Some(e),
            };
        }
    };
    let (branch, files) = parse_porcelain_status(&status_out);
    let recent_commits = run_git(&root, &["log", "-n", "12", "--oneline"])
        .map(|s| s.lines().map(|l| l.to_string()).collect())
        .unwrap_or_default();
    GitRepoState {
        root: Some(root),
        branch,
        files,
        recent_commits,
        error: None,
    }
}

pub fn stage_file(root: &Path, rel: &str) -> Result<(), String> {
    run_git(root, &["add", "--", rel]).map(|_| ())
}

pub fn unstage_file(root: &Path, rel: &str) -> Result<(), String> {
    run_git(root, &["reset", "HEAD", "--", rel]).map(|_| ())
}

pub fn discard_file(root: &Path, rel: &str) -> Result<(), String> {
    run_git(root, &["checkout", "--", rel]).map(|_| ())
}

pub fn file_diff(root: &Path, rel: &str, staged: bool) -> Result<String, String> {
    if staged {
        run_git(root, &["diff", "--cached", "--", rel])
    } else {
        run_git(root, &["diff", "--", rel])
    }
}

pub fn commit(root: &Path, msg: &str, amend: bool) -> Result<String, String> {
    let trimmed = msg.trim();
    if trimmed.is_empty() && !amend {
        return Err("提交信息不能为空".to_string());
    }
    let staged_check = run_git(root, &["diff", "--cached", "--name-only"]).unwrap_or_default();
    let has_staged = !staged_check.trim().is_empty();
    let mut args = vec!["commit"];
    if amend {
        args.push("--amend");
    } else if !has_staged {
        args.push("-a");
    }
    if trimmed.is_empty() && amend {
        args.push("--no-edit");
    } else {
        args.push("-m");
        args.push(trimmed);
    }
    run_git(root, &args)
}

pub fn add_to_gitignore(root: &Path, rel: &str) -> Result<(), String> {
    let gi_path = root.join(".gitignore");
    let existing = fs::read_to_string(&gi_path).unwrap_or_default();
    let entry = rel.replace('\\', "/");
    if existing.lines().any(|l| l.trim() == entry) {
        return Ok(());
    }
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&gi_path)
        .map_err(|e| format!("无法写入 .gitignore：{}", e))?;
    if !existing.is_empty() && !existing.ends_with('\n') {
        let _ = writeln!(f);
    }
    writeln!(f, "{}", entry).map_err(|e| format!("无法追加 .gitignore：{}", e))
}

pub fn pull_ff(root: &Path) -> Result<String, String> {
    run_git(root, &["pull", "--ff-only"])
}

pub fn push(root: &Path) -> Result<String, String> {
    run_git(root, &["push"])
}

// ─── 合并冲突解决器（对应 <<< / === / >>> 标记） ─────────────────────────────

pub fn scan_conflicts(lines: &[String]) -> Vec<ConflictBlock> {
    let mut out = Vec::new();
    let mut start: Option<(usize, String)> = None;
    let mut sep: Option<usize> = None;
    for (idx, line) in lines.iter().enumerate() {
        if let Some(label) = line.strip_prefix("<<<<<<<") {
            start = Some((idx, label.trim().to_string()));
            sep = None;
        } else if line.starts_with("=======") && start.is_some() && sep.is_none() {
            sep = Some(idx);
        } else if let Some(label) = line.strip_prefix(">>>>>>>") {
            if let (Some((s, cur_lbl)), Some(m)) = (start.take(), sep.take()) {
                out.push(ConflictBlock {
                    start: s,
                    sep: m,
                    end: idx,
                    current_label: cur_lbl,
                    incoming_label: label.trim().to_string(),
                });
            }
        }
    }
    out
}

pub fn resolve_conflict(
    lines: &[String],
    block: &ConflictBlock,
    choice: ConflictChoice,
) -> Vec<String> {
    let mut out = Vec::with_capacity(lines.len());
    out.extend_from_slice(&lines[..block.start]);
    match choice {
        ConflictChoice::Current => {
            if block.start + 1 <= block.sep {
                out.extend_from_slice(&lines[block.start + 1..block.sep]);
            }
        }
        ConflictChoice::Incoming => {
            if block.sep + 1 <= block.end {
                out.extend_from_slice(&lines[block.sep + 1..block.end]);
            }
        }
        ConflictChoice::Both => {
            if block.start + 1 <= block.sep {
                out.extend_from_slice(&lines[block.start + 1..block.sep]);
            }
            if block.sep + 1 <= block.end {
                out.extend_from_slice(&lines[block.sep + 1..block.end]);
            }
        }
        ConflictChoice::Neither => {}
    }
    if block.end + 1 < lines.len() {
        out.extend_from_slice(&lines[block.end + 1..]);
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

pub fn resolve_all_conflicts(lines: &[String], choice: ConflictChoice) -> (Vec<String>, usize) {
    let blocks = scan_conflicts(lines);
    let count = blocks.len();
    let mut cur = lines.to_vec();
    for block in blocks.into_iter().rev() {
        cur = resolve_conflict(&cur, &block, choice);
    }
    (cur, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_status_works() {
        let sample = "\
## main...origin/main
M  src/a.rs
 M src/b.rs
MM src/c.rs
?? src/new.rs
UU src/conflict.rs
R  old.rs -> new.rs
";
        let (branch, files) = parse_porcelain_status(sample);
        assert_eq!(branch, "main");
        assert_eq!(files.len(), 7);
        assert!(files[0].staged && files[0].path == "src/a.rs");
        assert!(!files[1].staged && files[1].path == "src/b.rs");
        assert!(files[2].staged && files[2].path == "src/c.rs");
        assert!(!files[3].staged && files[3].path == "src/c.rs");
        assert!(files[4].untracked && files[4].path == "src/new.rs");
        assert!(files[5].conflict && files[5].path == "src/conflict.rs");
        assert!(files[6].staged && files[6].path == "new.rs");
    }

    #[test]
    fn conflict_scan_and_resolve_work() {
        let lines: Vec<String> = vec![
            "top",
            "<<<<<<< HEAD",
            "ours-1",
            "=======",
            "theirs-1",
            ">>>>>>> feat",
            "mid",
            "<<<<<<< HEAD",
            "ours-2",
            "=======",
            "theirs-2",
            ">>>>>>> feat",
            "bot",
        ]
        .into_iter()
        .map(String::from)
        .collect();
        let blocks = scan_conflicts(&lines);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].current_label, "HEAD");
        assert_eq!(blocks[0].incoming_label, "feat");

        let r_cur = resolve_conflict(&lines, &blocks[0], ConflictChoice::Current);
        assert_eq!(r_cur[1], "ours-1");
        let r_inc = resolve_conflict(&lines, &blocks[0], ConflictChoice::Incoming);
        assert_eq!(r_inc[1], "theirs-1");
        let r_both = resolve_conflict(&lines, &blocks[0], ConflictChoice::Both);
        assert_eq!(&r_both[1..3], &["ours-1".to_string(), "theirs-1".to_string()]);
        let r_none = resolve_conflict(&lines, &blocks[0], ConflictChoice::Neither);
        assert_eq!(r_none[1], "mid");

        let (all_cur, n) = resolve_all_conflicts(&lines, ConflictChoice::Current);
        assert_eq!(n, 2);
        assert_eq!(all_cur, vec!["top", "ours-1", "mid", "ours-2", "bot"]);
    }
}
