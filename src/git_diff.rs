use crate::model::ParsedBlock;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone, Default)]
pub struct ChangeSummary {
    pub base: String,
    pub whole_files: BTreeSet<String>,
    pub line_ranges: BTreeMap<String, Vec<(usize, usize)>>,
    pub changed_paths: BTreeSet<String>,
    pub exempt_commit: bool,
}

impl ChangeSummary {
    pub fn is_file_touched(&self, rel_path: &str) -> bool {
        self.whole_files.contains(rel_path)
            || self.line_ranges.contains_key(rel_path)
            || self.changed_paths.contains(rel_path)
    }

    pub fn is_block_touched(&self, block: &ParsedBlock) -> bool {
        if self.whole_files.contains(&block.file) {
            return true;
        }
        self.line_ranges.get(&block.file).is_some_and(|ranges| {
            ranges
                .iter()
                .any(|&(a, b)| a <= block.end && b >= block.line)
        })
    }
}

pub fn inspect_changes(workspace_root: &Path, git_repos: &[String]) -> ChangeSummary {
    let mut summary = ChangeSummary {
        base: "unavailable".to_string(),
        ..Default::default()
    };
    let mut any_dirty = false;
    let mut any_repo = false;
    let mut all_exempt = true;

    for repo_rel in git_repos {
        let repo_dir = workspace_root.join(repo_rel);
        if !repo_dir.exists() {
            continue;
        }
        let prefix = if repo_rel == "." || repo_rel.is_empty() {
            String::new()
        } else {
            format!("{}/", repo_rel.trim_end_matches('/'))
        };

        let Some(status_out) = run_git(
            &repo_dir,
            &["status", "--porcelain", "--untracked-files=all"],
        ) else {
            continue;
        };
        any_repo = true;
        let dirty = !status_out.trim().is_empty();
        if dirty {
            any_dirty = true;
            all_exempt = false;
            for line in status_out.lines() {
                if line.len() > 3 {
                    let raw_p = line[3..].trim();
                    let p = format!("{prefix}{raw_p}");
                    summary.changed_paths.insert(p.clone());
                    if line.starts_with("??") {
                        summary.whole_files.insert(p);
                    }
                }
            }
            if let Some(diff) = run_git(&repo_dir, &["diff", "--unified=0", "HEAD"]) {
                parse_unified_diff(&diff, &prefix, &mut summary);
            }
        } else {
            if let Some(msg) = run_git(&repo_dir, &["log", "-1", "--format=%B", "HEAD"]) {
                if !is_exempt_commit_message(&msg) {
                    all_exempt = false;
                }
            } else {
                all_exempt = false;
            }
            if let Some(diff) = run_git(&repo_dir, &["diff", "--unified=0", "HEAD~1", "HEAD"]) {
                parse_unified_diff(&diff, &prefix, &mut summary);
            }
        }
    }

    if any_repo {
        summary.base = if any_dirty {
            "working tree against HEAD".to_string()
        } else {
            "HEAD~1..HEAD".to_string()
        };
        summary.exempt_commit = !any_dirty && all_exempt;
    }
    summary
}

fn is_exempt_commit_message(msg: &str) -> bool {
    let lower = msg.to_ascii_lowercase();
    if lower.contains("business: unchanged") {
        return true;
    }
    let first = lower.lines().next().unwrap_or("").trim();
    for pfx in [
        "refactor", "perf", "test", "chore", "docs", "ci", "build", "style",
    ] {
        if first.starts_with(&format!("{pfx}:")) || first.starts_with(&format!("{pfx}(")) {
            return true;
        }
    }
    false
}

fn run_git(cwd: &Path, args: &[&str]) -> Option<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(cwd)
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

fn parse_unified_diff(diff: &str, prefix: &str, summary: &mut ChangeSummary) {
    let mut cur_file: Option<String> = None;
    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ ") {
            if rest == "/dev/null" {
                cur_file = None;
            } else if let Some(rel) = rest.strip_prefix("b/") {
                let p = format!("{prefix}{rel}");
                summary.changed_paths.insert(p.clone());
                summary.line_ranges.entry(p.clone()).or_default();
                cur_file = Some(p);
            }
            continue;
        }
        if let Some(after_at) = line.strip_prefix("@@ -")
            && let Some(file) = &cur_file
            && let Some((_, plus_part)) = after_at.split_once(" +")
            && let Some((nums, _)) = plus_part.split_once(" @@")
        {
            let (start, count) = match nums.split_once(',') {
                Some((s, c)) => (
                    s.parse::<usize>().unwrap_or(1),
                    c.parse::<usize>().unwrap_or(1),
                ),
                None => (nums.parse::<usize>().unwrap_or(1), 1),
            };
            let end = start + count.max(1) - 1;
            summary
                .line_ranges
                .entry(file.clone())
                .or_default()
                .push((start, end));
        }
    }
}
