use crate::git_diff::ChangeSummary;
use crate::model::{
    BlockKind, NodePosition, ParsedBlock, ParsedModel, Problem, is_board_furniture,
    is_virtual_screen,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub struct ValidateContext<'a> {
    pub root_file: &'a str,
    pub business_dir: &'a str,
    pub entry_state: &'a str,
    pub screen_frames: Option<&'a BTreeSet<String>>,
    pub system_frames: Option<&'a BTreeSet<String>>,
    pub path_exists: &'a dyn Fn(&str) -> bool,
}

fn normalize_key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase()
}

pub fn validate(model: &ParsedModel, ctx: &ValidateContext<'_>) -> Vec<Problem> {
    let mut problems = model.problems.clone();
    let mut add = |file: &str, line: usize, rule: u8, message: String| {
        problems.push(Problem {
            file: file.to_string(),
            line,
            rule,
            message,
        });
    };

    // Rule 1: Root state declared once in root_file with >= 1 outgoing transition
    let roots: Vec<&ParsedBlock> = model
        .states
        .iter()
        .filter(|s| s.id == ctx.entry_state && s.file == ctx.root_file)
        .collect();
    if roots.len() != 1 {
        add(
            ctx.root_file,
            1,
            1,
            format!(
                "{} must define ## State: `{}` once (found {})",
                ctx.root_file,
                ctx.entry_state,
                roots.len()
            ),
        );
    } else if roots[0].transitions.is_empty() {
        add(
            &roots[0].file,
            roots[0].line,
            1,
            format!(
                "{} must have at least one outgoing transition",
                ctx.entry_state
            ),
        );
    }

    // Rule 2: Globally unique State and Law IDs
    let mut seen: BTreeMap<String, (&str, usize)> = BTreeMap::new();
    for blk in model.states.iter().chain(model.laws.iter()) {
        if let Some(&(first_file, first_line)) = seen.get(&blk.id) {
            add(
                &blk.file,
                blk.line,
                2,
                format!(
                    "duplicate ID {} (first at {first_file}:{first_line})",
                    blk.id
                ),
            );
        } else {
            seen.insert(blk.id.clone(), (&blk.file, blk.line));
        }
    }

    let root_prefix = ctx.entry_state.split('.').next().unwrap_or("app");
    let root_dot = format!("{root_prefix}.");

    // Rule 3 & Rule 9 (front matter + owns_code)
    for file in &model.files {
        if file.path == ctx.root_file {
            for b in &file.blocks {
                if !b.id.starts_with(&root_dot) {
                    add(
                        &b.file,
                        b.line,
                        3,
                        format!("{} in {} must start with {root_dot}", b.id, ctx.root_file),
                    );
                }
            }
            continue;
        }
        if file.dir_scope.is_none() {
            for b in &file.blocks {
                add(
                    &b.file,
                    b.line,
                    3,
                    format!("{} is outside {}/<scope>/*.md", b.id, ctx.business_dir),
                );
            }
            continue;
        }
        let dir_scope = file.dir_scope.as_deref().unwrap();
        let Some(meta) = &file.meta else {
            add(
                &file.path,
                1,
                3,
                "missing front matter with scope and owns_code".to_string(),
            );
            continue;
        };
        if meta.scope.as_deref() != Some(dir_scope) {
            add(
                &file.path,
                meta.line,
                3,
                format!(
                    "front-matter scope \"{}\" does not match folder \"{dir_scope}\"",
                    meta.scope.as_deref().unwrap_or("")
                ),
            );
        }
        if meta.owns.is_empty() {
            add(
                &file.path,
                meta.line,
                9,
                "owns_code must name at least one path".to_string(),
            );
        }
        for own in &meta.owns {
            if !(ctx.path_exists)(&own.path) {
                add(
                    &file.path,
                    own.line,
                    9,
                    format!("owns_code path \"{}\" does not exist", own.path),
                );
            }
        }
        let scope_dot = format!("{dir_scope}.");
        for b in &file.blocks {
            if b.id.starts_with(&root_dot) {
                add(
                    &b.file,
                    b.line,
                    3,
                    format!(
                        "{} starts with {root_dot}, which only {} may declare",
                        b.id, ctx.root_file
                    ),
                );
            } else if !b.id.starts_with(&scope_dot) {
                add(
                    &b.file,
                    b.line,
                    3,
                    format!("{} must start with {scope_dot}", b.id),
                );
            }
        }
    }

    // Rule 9: Required fields, valid status, valid Laws
    let law_ids: BTreeSet<&str> = model.laws.iter().map(|l| l.id.as_str()).collect();
    for blk in model.states.iter().chain(model.laws.iter()) {
        let req: &[(&str, &str, bool)] = match blk.kind {
            BlockKind::State => &[
                ("title", "Title", !blk.title.is_empty()),
                ("status", "Status", !blk.status.is_empty()),
                ("screens", "Screens", !blk.screens.is_empty()),
                ("userSees", "User sees", !blk.user_sees.is_empty()),
                ("rules", "Rules", !blk.rules.is_empty()),
            ],
            BlockKind::Law => &[
                ("title", "Title", !blk.title.is_empty()),
                ("rules", "Rules", !blk.rules.is_empty()),
            ],
        };
        for &(key, label, ok) in req {
            if !ok {
                let line = blk.fields.get(key).copied().unwrap_or(blk.line);
                add(&blk.file, line, 9, format!("{} is missing {label}", blk.id));
            }
        }
        if blk.kind == BlockKind::State {
            if !blk.status.is_empty() && !matches!(blk.status.as_str(), "active" | "later") {
                let line = blk.fields.get("status").copied().unwrap_or(blk.line);
                add(
                    &blk.file,
                    line,
                    9,
                    format!(
                        "{} has status \"{}\"; expected `active` or `later`",
                        blk.id, blk.status
                    ),
                );
            }
            for law in &blk.laws {
                if !law_ids.contains(law.id.as_str()) {
                    add(
                        &blk.file,
                        law.line,
                        9,
                        format!("{} names unknown law {}", blk.id, law.id),
                    );
                }
            }
        }
    }

    // Rule 4, 6, 7: Broken targets, dead-end traps, ambiguous duplicate transitions
    let state_by_id: BTreeMap<&str, &ParsedBlock> =
        model.states.iter().map(|s| (s.id.as_str(), s)).collect();
    for s in &model.states {
        let mut by_trigger: BTreeMap<String, &str> = BTreeMap::new();
        for t in &s.transitions {
            if !state_by_id.contains_key(t.target.as_str()) {
                add(
                    &s.file,
                    t.line,
                    4,
                    format!("{} transitions to unknown state {}", s.id, t.target),
                );
            }
            let key = format!("{}||{}", normalize_key(&t.trigger), normalize_key(&t.guard));
            if let Some(&prev) = by_trigger.get(&key)
                && prev != t.target
            {
                let guard_fmt = if t.guard.is_empty() {
                    String::new()
                } else {
                    format!(" [{}]", t.guard)
                };
                add(
                    &s.file,
                    t.line,
                    7,
                    format!(
                        "{} has ambiguous transition \"{}{guard_fmt}\": leads to both {prev} and {}",
                        s.id, t.trigger, t.target
                    ),
                );
            } else {
                by_trigger.insert(key, t.target.as_str());
            }
        }
        if s.status == "active" && !s.transitions.iter().any(|t| t.target != s.id) {
            add(
                &s.file,
                s.line,
                6,
                format!("{} is active and has no transition to another state", s.id),
            );
        }
    }

    // Rule 5: BFS Reachability from entry_state
    if state_by_id.contains_key(ctx.entry_state) {
        let mut reached: BTreeSet<&str> = BTreeSet::new();
        let mut q: VecDeque<&str> = VecDeque::new();
        reached.insert(ctx.entry_state);
        q.push_back(ctx.entry_state);
        while let Some(id) = q.pop_front() {
            if let Some(st) = state_by_id.get(id) {
                for t in &st.transitions {
                    if state_by_id.contains_key(t.target.as_str())
                        && reached.insert(t.target.as_str())
                    {
                        q.push_back(t.target.as_str());
                    }
                }
            }
        }
        for s in &model.states {
            if !reached.contains(s.id.as_str()) {
                add(
                    &s.file,
                    s.line,
                    5,
                    format!("{} is not reachable from {}", s.id, ctx.entry_state),
                );
            }
        }
    }

    // Rule 8: Bidirectional screen frame coverage (when screens board exists)
    if let Some(screen_set) = ctx.screen_frames {
        let mut known: BTreeSet<&str> = screen_set.iter().map(String::as_str).collect();
        if let Some(sys_set) = ctx.system_frames {
            for f in sys_set {
                known.insert(f.as_str());
            }
        }
        let mut claimed: BTreeSet<&str> = BTreeSet::new();
        for s in &model.states {
            for frame in &s.screens {
                if is_virtual_screen(&frame.id) {
                    continue;
                }
                claimed.insert(frame.id.as_str());
                if !known.contains(frame.id.as_str()) {
                    add(
                        &s.file,
                        frame.line,
                        8,
                        format!("{} claims unknown screen frame {}", s.id, frame.id),
                    );
                }
            }
        }
        for id in screen_set {
            if !is_board_furniture(id) && !claimed.contains(id.as_str()) {
                add(
                    "screens",
                    1,
                    8,
                    format!("screen frame {id} is not claimed by any State"),
                );
            }
        }
    }

    problems
}

/// Rule 10 (`--diff`): Owned-Code Co-Change Gate.
/// Fails when code matched by `<scope>`'s `owns_code` is changed without any edit to `business/<scope>/*.md`,
/// unless the latest commit (when working tree is clean) is non-behavioral (`refactor:`, `perf:`, `test:`, `chore:`,
/// `docs:`, `ci:`, `build:`, `style:`) or contains a `Business: unchanged` trailer.
pub fn validate_co_change(model: &ParsedModel, change: &ChangeSummary) -> Vec<Problem> {
    let mut problems = Vec::new();
    if change.exempt_commit || change.changed_paths.is_empty() {
        return problems;
    }

    // Collect which business scopes had at least one contract file modified
    let mut touched_scopes: BTreeSet<String> = BTreeSet::new();
    for file in &model.files {
        if let Some(sc) = &file.dir_scope
            && change.is_file_touched(&file.path)
        {
            touched_scopes.insert(sc.clone());
        }
    }

    for file in &model.files {
        let (Some(sc), Some(meta)) = (&file.dir_scope, &file.meta) else {
            continue;
        };
        if touched_scopes.contains(sc) {
            continue;
        }
        for own in &meta.owns {
            let prefix = own.path.trim_end_matches('/');
            let hit = change
                .changed_paths
                .iter()
                .find(|p| *p == prefix || p.starts_with(&format!("{prefix}/")));
            if let Some(code_file) = hit {
                problems.push(Problem {
                    file: file.path.clone(),
                    line: own.line,
                    rule: 10,
                    message: format!(
                        "owned code \"{code_file}\" changed without updating any business/{sc}/*.md contract (update the contract first, or add 'Business: unchanged' / a refactor:/test:/chore: commit prefix)"
                    ),
                });
                break;
            }
        }
    }
    problems
}

/// BFS + Sugiyama barycenter layer layout (exported in `/api/map` & `--json` for compatibility).
pub fn layout_graph(
    nodes: &[(String, String)], // (id, scope)
    edges: &[(String, String)], // (from, to)
    roots: &[String],
) -> BTreeMap<String, NodePosition> {
    let ids: Vec<String> = nodes.iter().map(|(id, _)| id.clone()).collect();
    let scope_of: BTreeMap<String, String> = nodes.iter().cloned().collect();
    let mut out: BTreeMap<String, Vec<String>> =
        ids.iter().map(|id| (id.clone(), Vec::new())).collect();
    let mut inn: BTreeMap<String, Vec<String>> =
        ids.iter().map(|id| (id.clone(), Vec::new())).collect();

    for (from, to) in edges {
        if from != to
            && let Some(o) = out.get_mut(from)
            && inn.contains_key(to)
        {
            if !o.contains(to) {
                o.push(to.clone());
            }
            let i = inn.get_mut(to).unwrap();
            if !i.contains(from) {
                i.push(from.clone());
            }
        }
    }

    let mut depth: BTreeMap<String, usize> = BTreeMap::new();
    let mut queue: VecDeque<String> = VecDeque::new();
    for r in roots {
        if out.contains_key(r) && !depth.contains_key(r) {
            depth.insert(r.clone(), 0);
            queue.push_back(r.clone());
        }
    }
    while let Some(id) = queue.pop_front() {
        let d = depth[&id];
        for to in &out[&id] {
            if !depth.contains_key(to) {
                depth.insert(to.clone(), d + 1);
                queue.push_back(to.clone());
            }
        }
    }
    let last = depth.values().copied().max().map_or(0, |m| m + 1);
    for id in &ids {
        depth.entry(id.clone()).or_insert(last);
    }

    let max_layer = depth.values().copied().max().unwrap_or(0);
    let mut layers: Vec<Vec<String>> = vec![Vec::new(); max_layer + 1];
    for id in &ids {
        layers[depth[id]].push(id.clone());
    }

    let mut order: BTreeMap<String, usize> = BTreeMap::new();
    for layer in &mut layers {
        layer.sort_by(|a, b| scope_of[a].cmp(&scope_of[b]).then_with(|| a.cmp(b)));
        for (i, id) in layer.iter().enumerate() {
            order.insert(id.clone(), i);
        }
    }

    let mut pos = BTreeMap::new();
    for id in &ids {
        pos.insert(
            id.clone(),
            NodePosition {
                layer: depth[id],
                row: order[id],
            },
        );
    }
    pos
}
