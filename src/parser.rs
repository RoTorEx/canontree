use crate::model::{
    BlockKind, FrontMatter, OwnedPath, ParsedBlock, ParsedFile, ParsedModel, Problem, RefToken,
    RuleLine, Transition,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

pub fn source_files(
    root: &Path,
    root_file: &str,
    business_dir: &str,
    ignore_dirs: &[String],
) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    let root_md = root.join(root_file);
    if root_md.is_file() {
        let text = fs::read_to_string(&root_md)
            .map_err(|e| format!("failed to read {}: {e}", root_md.display()))?;
        out.push((root_file.to_string(), text));
    }
    let bdir = root.join(business_dir);
    if bdir.is_dir() {
        walk_business(&bdir, business_dir, ignore_dirs, &mut out)?;
    }
    Ok(out)
}

fn walk_business(
    dir: &Path,
    rel_prefix: &str,
    ignore_dirs: &[String],
    out: &mut Vec<(String, String)>,
) -> Result<(), String> {
    let entries =
        fs::read_dir(dir).map_err(|e| format!("failed to read {}: {e}", dir.display()))?;
    let mut names: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().to_string())
        .collect();
    names.sort();
    for name in names {
        let full = dir.join(&name);
        let rel = format!("{rel_prefix}/{name}");
        if full.is_dir() {
            if !ignore_dirs.iter().any(|ig| ig == &name) {
                walk_business(&full, &rel, ignore_dirs, out)?;
            }
        } else if name.ends_with(".md") {
            let text = fs::read_to_string(&full)
                .map_err(|e| format!("failed to read {}: {e}", full.display()))?;
            out.push((rel, text));
        }
    }
    Ok(())
}

pub fn parse_files(files: &[(String, String)], business_dir: &str) -> ParsedModel {
    let mut model = ParsedModel::default();

    for (path, text) in files {
        let lines: Vec<&str> = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l))
            .collect();
        let parts: Vec<&str> = path.split('/').collect();
        let dir_scope = if parts.len() >= 3 && parts[0] == business_dir {
            Some(parts[1].to_string())
        } else {
            None
        };
        let meta = parse_front_matter(&lines);
        let mut file_blocks: Vec<ParsedBlock> = Vec::new();
        let mut current: Option<ParsedBlock> = None;
        let mut active_field: Option<&'static str> = None;

        let close_current = |cur: &mut Option<ParsedBlock>,
                             end_line: usize,
                             out_blocks: &mut Vec<ParsedBlock>,
                             model: &mut ParsedModel| {
            if let Some(mut blk) = cur.take() {
                blk.end = end_line;
                out_blocks.push(blk.clone());
                match blk.kind {
                    BlockKind::State => model.states.push(blk),
                    BlockKind::Law => model.laws.push(blk),
                }
            }
        };

        for (idx, &line) in lines.iter().enumerate() {
            let line_no = idx + 1;
            if let Some((kind, id)) = parse_block_heading(line) {
                close_current(
                    &mut current,
                    line_no.saturating_sub(1),
                    &mut file_blocks,
                    &mut model,
                );
                active_field = None;
                current = Some(ParsedBlock {
                    kind,
                    id,
                    file: path.clone(),
                    line: line_no,
                    end: lines.len(),
                    title: String::new(),
                    status: String::new(),
                    screens: Vec::new(),
                    laws: Vec::new(),
                    user_sees: String::new(),
                    rules: Vec::new(),
                    transitions: Vec::new(),
                    fields: BTreeMap::new(),
                });
                continue;
            }
            if line.starts_with("# ") || line.starts_with("## ") {
                close_current(
                    &mut current,
                    line_no.saturating_sub(1),
                    &mut file_blocks,
                    &mut model,
                );
                active_field = None;
                continue;
            }
            let Some(blk) = current.as_mut() else {
                continue;
            };

            if let Some((raw_key, raw_val)) = parse_field_line(line) {
                let mapped = match raw_key {
                    "Title" => Some("title"),
                    "Status" => Some("status"),
                    "Screens" => Some("screens"),
                    "Laws" => Some("laws"),
                    "User sees" => Some("userSees"),
                    "Rules" => Some("rules"),
                    "Transitions" => Some("transitions"),
                    _ => None,
                };
                active_field = mapped;
                let Some(key) = mapped else {
                    model.problems.push(Problem {
                        file: path.clone(),
                        line: line_no,
                        rule: 9,
                        message: format!("unknown field \"{raw_key}\" in {}", blk.id),
                    });
                    continue;
                };
                blk.fields.insert(key.to_string(), line_no);
                let val = raw_val.trim();
                match key {
                    "title" => blk.title = val.to_string(),
                    "userSees" => blk.user_sees = val.to_string(),
                    "status" => {
                        let ticks = extract_backticked(val);
                        blk.status = ticks.into_iter().next().unwrap_or_else(|| val.to_string());
                    }
                    "screens" => {
                        blk.screens = extract_backticked(val)
                            .into_iter()
                            .map(|id| RefToken { id, line: line_no })
                            .collect();
                    }
                    "laws" => {
                        blk.laws = extract_backticked(val)
                            .into_iter()
                            .map(|id| RefToken { id, line: line_no })
                            .collect();
                    }
                    _ => {}
                }
                continue;
            }

            if let Some(item_text) = parse_indented_bullet(line) {
                if active_field == Some("rules") {
                    blk.rules.push(RuleLine {
                        text: item_text.to_string(),
                        line: line_no,
                    });
                    continue;
                }
                if active_field == Some("transitions") {
                    match parse_transition(item_text, line_no) {
                        Some(tr) => blk.transitions.push(tr),
                        None => model.problems.push(Problem {
                            file: path.clone(),
                            line: line_no,
                            rule: 4,
                            message: format!("unreadable transition in {}: {item_text}", blk.id),
                        }),
                    }
                    continue;
                }
            }

            if active_field == Some("rules")
                && line.starts_with("    ")
                && !line.trim().is_empty()
                && let Some(last_rule) = blk.rules.last_mut()
            {
                last_rule.text.push(' ');
                last_rule.text.push_str(line.trim());
            }
        }

        close_current(&mut current, lines.len(), &mut file_blocks, &mut model);
        model.files.push(ParsedFile {
            path: path.clone(),
            dir_scope,
            meta,
            blocks: file_blocks,
        });
    }

    model
}

fn parse_front_matter(lines: &[&str]) -> Option<FrontMatter> {
    if lines.first().copied() != Some("---") {
        return None;
    }
    let end = lines
        .iter()
        .skip(1)
        .position(|&l| l == "---")
        .map(|i| i + 1)?;
    let mut meta = FrontMatter {
        scope: None,
        service: None,
        owns: Vec::new(),
        line: 1,
    };
    let mut in_owns = false;
    for (idx, &line) in lines.iter().enumerate().take(end).skip(1) {
        let line_no = idx + 1;
        if let Some((k, v)) = line.split_once(':')
            && !k.starts_with(' ')
            && k.chars().all(|c| c.is_ascii_lowercase() || c == '_')
        {
            in_owns = false;
            let key = k.trim();
            let val = v.trim();
            if key == "scope" {
                meta.scope = Some(val.trim_matches('"').trim_matches('\'').to_string());
            } else if key == "service" {
                meta.service = Some(val.trim_matches('"').trim_matches('\'').to_string());
            } else if key == "owns_code" {
                in_owns = true;
            }
            continue;
        }
        let trimmed_start = line.trim_start();
        if in_owns
            && line.starts_with(' ')
            && let Some(rest) = trimmed_start.strip_prefix("- ")
        {
            let p = rest.trim().trim_matches('"').trim_matches('\'').to_string();
            if !p.is_empty() {
                meta.owns.push(OwnedPath {
                    path: p,
                    line: line_no,
                });
            }
        }
    }
    Some(meta)
}

fn parse_block_heading(line: &str) -> Option<(BlockKind, String)> {
    let rest = line.strip_prefix("## ")?;
    let (kind, after) = if let Some(a) = rest.strip_prefix("State: `") {
        (BlockKind::State, a)
    } else {
        let a = rest.strip_prefix("Law: `")?;
        (BlockKind::Law, a)
    };
    let id = after
        .strip_suffix('`')
        .or_else(|| after.trim_end().strip_suffix('`'))?;
    if id.contains('`') || id.trim().is_empty() {
        return None;
    }
    Some((kind, id.trim().to_string()))
}

fn parse_field_line(line: &str) -> Option<(&str, &str)> {
    let rest = line.strip_prefix("- **")?;
    let (key, val) = rest.split_once(":**")?;
    if key.chars().all(|c| c.is_ascii_alphabetic() || c == ' ') {
        Some((key, val))
    } else {
        None
    }
}

fn parse_indented_bullet(line: &str) -> Option<&str> {
    if !line.starts_with("  ") {
        return None;
    }
    let trimmed = line.trim_start_matches(' ');
    trimmed.strip_prefix("- ").map(str::trim)
}

pub fn extract_backticked(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '`' {
            let mut buf = String::new();
            let mut closed = false;
            for nc in chars.by_ref() {
                if nc == '`' {
                    closed = true;
                    break;
                }
                buf.push(nc);
            }
            if closed && !buf.trim().is_empty() {
                out.push(buf.trim().to_string());
            }
        }
    }
    out
}

/// Parses: `<trigger>` `[<guard>]` -> `<target>` : <effect>
pub fn parse_transition(s: &str, line: usize) -> Option<Transition> {
    let rest = s.strip_prefix('`')?;
    let (trigger, mut after) = rest.split_once('`')?;
    after = after.trim_start();
    let mut guard = String::new();
    if let Some(g_rest) = after.strip_prefix("`[") {
        let (g, rem) = g_rest.split_once("]`")?;
        guard = g.trim().to_string();
        after = rem.trim_start();
    }
    after = after.strip_prefix("->")?.trim_start();
    let t_rest = after.strip_prefix('`')?;
    let (target, rem) = t_rest.split_once('`')?;
    let rem = rem.trim_start();
    let effect = if rem.is_empty() {
        String::new()
    } else {
        let eff = rem.strip_prefix(':')?;
        eff.trim().to_string()
    };
    if trigger.trim().is_empty() || target.trim().is_empty() {
        return None;
    }
    Some(Transition {
        trigger: trigger.trim().to_string(),
        guard,
        target: target.trim().to_string(),
        effect,
        line,
    })
}
